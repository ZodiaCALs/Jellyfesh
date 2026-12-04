"""Chooses AI Sorting's mood anchors (and checks the lead) from the mood matrix, offline.

A text-model run started with `attach` off prints the mood matrix in its job log
(src/eval.rs, lines starting `mood-matrix `):

    gh workflow run text-model.yml -f attach=false
    gh run list --workflow text-model.yml --limit 1        # the run's id
    gh api repos/OWNER/REPO/actions/runs/RUN/jobs --jq '.jobs[0].id'
    gh api repos/OWNER/REPO/actions/jobs/JOB/logs > job.log
    python3 plugins/ai-sorting/tools/tune_moods.py job.log --lead 0.10 --seeds 7,1,2,3,4 --rust

Needs Python 3 and numpy; not the model. A prototype is the normalised sum of
its sentences, so for a set A its score for a passage p is
sum(S[p, A]) / sqrt(sum(G[A, A])), with S and G from the matrix. The verdict
follows mood::choose: a softmax over the four scores at TEMPERATURE; the top
mood wins when its probability is at least 1/4 + lead and leads the runner-up
by MARGIN, otherwise unclear.

The objective is balanced accuracy over five classes (the four moods, and
unclear for the neutral passages) and every language: the mean of the
(class, language) cells' accuracies. Each mood's prototype grows round-robin,
one item a round (an idea in all its languages, or one sentence), choosing the
item that most improves a smooth stand-in for the objective on the training
passages: each cell's mean log-probability of its class (for neutral passages,
of every mood evenly). The number of rounds k, and the lead unless --lead fixes
it, are chosen on training passages only. Nested cross-validation (one passage
of every cell held out per fold) estimates the accuracy of the whole choice.

How the anchors in src/tuning.rs were chosen, from run 47236751963:
    tune_moods.py job.log --lead 0.10 --seeds 7,1,2,3,4
gave k = 15 ideas per mood, 80.8 % nested over the five seeds.
"""

import argparse
import json
import math
from collections import defaultdict

import numpy as np

MOODS = ["calm", "upbeat", "sad", "romantic"]
CLASSES = MOODS + ["unclear"]
LEADS = np.round(np.arange(0.0, 0.701, 0.01), 3)


def load(path):
    """The matrix in a job log: header, candidates, S, G, today's scores, labels, languages."""
    rows = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            at = line.find("mood-matrix ")
            if at >= 0:
                rows.append(json.loads(line[at + len("mood-matrix "):]))
    if not rows:
        raise SystemExit(f"{path}: no mood matrix (was the run started with attach off?)")
    header, end = rows[0], rows[-1]
    if header["kind"] != "header" or end["kind"] != "end" or end["lines"] != len(rows):
        raise SystemExit(f"{path}: the mood matrix is incomplete")
    cands = [r for r in rows if r["kind"] == "candidate"]
    passages = [r for r in rows if r["kind"] == "passage"]
    assert len(cands) == header["candidates"] and len(passages) == header["passages"]
    n = len(cands)
    G = np.zeros((n, n))
    for i, c in enumerate(cands):
        g = np.array(c["gram"], dtype=float)
        assert len(g) == n - i
        G[i, i:] = g
        G[i:, i] = g
    S = np.array([p["scores"] for p in passages], dtype=float)
    today = np.array([p["current"] for p in passages], dtype=float)
    y = np.array([CLASSES.index(p["mood"]) for p in passages])
    lang = np.array([p["lang"] for p in passages])
    return header, cands, S, G, today, y, lang


def proto_scores(S, G, sets):
    out = np.zeros((S.shape[0], len(sets)))
    for m, A in enumerate(sets):
        A = list(A)
        out[:, m] = S[:, A].sum(1) / math.sqrt(max(G[np.ix_(A, A)].sum(), 1e-12))
    return out


def probabilities(scores, T):
    z = scores / T
    z = z - z.max(1, keepdims=True)
    e = np.exp(z)
    return e / e.sum(1, keepdims=True)


def verdicts(scores, T, lead, margin):
    """mood::choose: the top mood's index, or 4 for unclear."""
    p = probabilities(scores, T)
    order = np.argsort(-p, 1)
    r = np.arange(len(p))
    p1, p2 = p[r, order[:, 0]], p[r, order[:, 1]]
    ok = (p1 >= 0.25 + lead - 1e-9) & (p1 - p2 >= margin - 1e-9)
    return np.where(ok, order[:, 0], 4)


def cell_lists(y, lang, idx):
    groups = defaultdict(list)
    for i in idx:
        groups[(int(y[i]), str(lang[i]))].append(i)
    return [np.array(g) for _, g in sorted(groups.items())]


def balanced(pred, y, cells):
    return float(np.mean([np.mean(pred[g] == y[g]) for g in cells]))


def best_lead(scores, y, cells, T, margin):
    """The lead with the best balanced accuracy on `cells` (the smaller on ties)."""
    best = (-1.0, 0.0)
    for lead in LEADS:
        acc = balanced(verdicts(scores, T, lead, margin), y, cells)
        if acc > best[0] + 1e-12:
            best = (acc, float(lead))
    return best[1]


class Grower:
    """Grows the four prototypes round-robin on the training passages `idx`."""

    def __init__(self, S, G, y, lang, idx, items, T):
        self.G, self.T, self.items = G, T, items
        self.idx = np.array(idx)
        self.y = y[self.idx]
        pos = {int(i): k for k, i in enumerate(self.idx)}
        self.cells = [np.array([pos[int(i)] for i in g]) for g in cell_lists(y, lang, self.idx)]
        St = S[self.idx]
        self.item_S = [np.stack([St[:, list(it)].sum(1) for it in items[m]], 1) for m in range(4)]
        self.item_self = [np.array([G[np.ix_(it, it)].sum() for it in items[m]]) for m in range(4)]
        self.item_G = [np.stack([G[:, list(it)].sum(1) for it in items[m]], 1) for m in range(4)]

    def stand_in(self, scores, m, new_col):
        """The stand-in objective for every candidate column of mood m (P x I)."""
        T = self.T
        z_new = new_col / T
        z = scores / T
        others = [k for k in range(4) if k != m]
        zo = z[:, others]
        mx = np.maximum(z_new, zo.max(1, keepdims=True))
        lse = mx + np.log(np.exp(z_new - mx) + np.exp(zo[:, :, None] - mx[:, None, :]).sum(1))
        total = np.zeros(z_new.shape[1])
        for g in self.cells:
            c = int(self.y[g[0]])
            if c == m:
                logp = z_new[g] - lse[g]
            elif c < 4:
                logp = z[g, c][:, None] - lse[g]
            else:
                logp = (z_new[g] + zo[g].sum(1, keepdims=True)) / 4 - lse[g]
            total += logp.mean(0)
        return total / len(self.cells)

    def run(self, rounds):
        """The items chosen per mood after each round."""
        P = len(self.idx)
        sums = [np.zeros(P) for _ in range(4)]
        grams = [0.0] * 4
        cross = [np.zeros(self.G.shape[0]) for _ in range(4)]
        chosen = [[] for _ in range(4)]
        scores = np.zeros((P, 4))
        states = []
        # Round 1: each mood's item its own passages score highest against the rest.
        for m in range(4):
            col = self.item_S[m] / np.sqrt(np.maximum(self.item_self[m], 1e-12))
            mine = self.y == m
            self._add(m, int(np.argmax(col[mine].mean(0) - col[~mine].mean(0))), sums, grams, cross, chosen)
            scores[:, m] = sums[m] / math.sqrt(max(grams[m], 1e-12))
        states.append([list(c) for c in chosen])
        for _ in range(1, rounds):
            for m in range(4):
                free = np.array([j for j in range(len(self.items[m])) if j not in chosen[m]])
                if not len(free):
                    continue
                new_sum = sums[m][:, None] + self.item_S[m][:, free]
                cross_items = np.array([cross[m][list(self.items[m][j])].sum() for j in free])
                new_gram = grams[m] + 2 * cross_items + self.item_self[m][free]
                new_col = new_sum / np.sqrt(np.maximum(new_gram, 1e-12))
                j = int(free[int(np.argmax(self.stand_in(scores, m, new_col)))])
                self._add(m, j, sums, grams, cross, chosen)
                scores[:, m] = sums[m] / math.sqrt(max(grams[m], 1e-12))
            states.append([list(c) for c in chosen])
        return states

    def _add(self, m, j, sums, grams, cross, chosen):
        it = list(self.items[m][j])
        grams[m] += 2 * cross[m][it].sum() + self.G[np.ix_(it, it)].sum()
        sums[m] = sums[m] + self.item_S[m][:, j]
        cross[m] = cross[m] + self.item_G[m][:, j]
        chosen[m].append(j)


def sets_of(items, state):
    return [[i for j in state[m] for i in items[m][j]] for m in range(4)]


def folds_of(y, lang, n_folds, seed):
    rng = np.random.default_rng(seed)
    fold = np.zeros(len(y), dtype=int)
    for g in cell_lists(y, lang, range(len(y))):
        g = list(g)
        rng.shuffle(g)
        for r, i in enumerate(g):
            fold[i] = r % n_folds
    return fold


def lead_for(scores, y, lang, train, T, margin, fixed):
    if fixed is not None:
        return fixed
    cells = [np.searchsorted(train, g) for g in cell_lists(y, lang, train)]
    return best_lead(scores[train], y[train], cells, T, margin)


def cv_by_k(S, G, y, lang, idx, items, T, margin, K, n_folds, seed, fixed):
    """Cross-validated balanced accuracy within `idx` for k = 1..K."""
    idx = np.array(idx)
    fold = folds_of(y[idx], lang[idx], n_folds, seed)
    preds = np.full((K, len(y)), -1)
    for f in range(n_folds):
        train, test = idx[fold != f], idx[fold == f]
        for k, state in enumerate(Grower(S, G, y, lang, train, items, T).run(K)):
            sc = proto_scores(S, G, sets_of(items, state))
            preds[k, test] = verdicts(sc[test], T, lead_for(sc, y, lang, train, T, margin, fixed), margin)
    cells = cell_lists(y, lang, idx)
    return [balanced(preds[k], y, cells) for k in range(K)]


def largest_best(accs):
    """The largest k (1-based) among the best."""
    accs = np.round(accs, 6)
    return len(accs) - int(np.argmax(accs[::-1]))


def nested(S, G, y, lang, items, T, margin, K, n_folds, seed, fixed):
    """Balanced accuracy of the whole choice on passages that had no say in it."""
    everyone = np.arange(len(y))
    outer = folds_of(y, lang, n_folds, seed)
    pred = np.full(len(y), -1)
    ks = []
    for f in range(n_folds):
        train, test = everyone[outer != f], everyone[outer == f]
        k = largest_best(cv_by_k(S, G, y, lang, train, items, T, margin, K, n_folds - 1, seed + 1, fixed))
        ks.append(k)
        sc = proto_scores(S, G, sets_of(items, Grower(S, G, y, lang, train, items, T).run(k)[k - 1]))
        pred[test] = verdicts(sc[test], T, lead_for(sc, y, lang, train, T, margin, fixed), margin)
    return balanced(pred, y, cell_lists(y, lang, everyone)), ks, pred


def report(pred, y, lang, top=None):
    out = []
    for c, name in enumerate(CLASSES):
        sel = y == c
        if sel.any():
            line = f"  {name:>9} {sel.sum():3d}  right {np.mean(pred[sel] == c) * 100:5.1f} %  unclear {np.mean(pred[sel] == 4) * 100:5.1f} %"
            if top is not None and c < 4:
                line += f"  top alone {np.mean(top[sel] == c) * 100:5.1f} %"
            out.append(line)
    moods = y < 4
    for l in sorted(set(lang)):
        sel = (lang == l) & moods
        neutral = (lang == l) & ~moods
        out.append(f"  {l:>9} {sel.sum():3d}  moods right {np.mean(pred[sel] == y[sel]) * 100:5.1f} %"
                   + (f"  neutral left unclear {np.mean(pred[neutral] == 4) * 100:5.1f} %" if neutral.any() else ""))
    wrong = np.mean((pred[moods] != y[moods]) & (pred[moods] != 4)) * 100
    out.append(f"  moods: right {np.mean(pred[moods] == y[moods]) * 100:.1f} %, wrong mood {wrong:.1f} %, unclear {np.mean(pred[moods] == 4) * 100:.1f} %")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("log", help="a text-model job log with the mood matrix")
    ap.add_argument("--granularity", choices=["idea", "sentence"], default="idea",
                    help="grow prototypes by whole ideas (every language at once) or single sentences")
    ap.add_argument("--with-current", action="store_true", help="today's anchors that are not ideas may be chosen too")
    ap.add_argument("--max-k", type=int, default=18, help="the most rounds tried")
    ap.add_argument("--folds", type=int, default=10)
    ap.add_argument("--seeds", default="7", help="fold seeds for the nested estimate, e.g. 7,1,2,3,4")
    ap.add_argument("--lead", type=float, help="keep the lead fixed instead of choosing it")
    ap.add_argument("--explore", action="store_true", help="also try other temperatures and margins")
    ap.add_argument("--rust", action="store_true", help="print the chosen anchors as src/tuning.rs constants")
    args = ap.parse_args()

    header, cands, S, G, today, y, lang = load(args.log)
    T, margin = header["temperature"], header["margin"]
    lead_today = header["lyrics_lead"]
    everyone = np.arange(len(y))
    cells = cell_lists(y, lang, everyone)
    print(f"{len(cands)} candidates, {len(y)} passages; temperature {T}, margin {margin}, lead {lead_today}")

    # Today's prototypes rebuilt from their anchors must score as printed.
    today_sets = [[i for i, c in enumerate(cands) if c["current"] and c["mood"] == m] for m in MOODS]
    diff = np.abs(proto_scores(S, G, today_sets) - today).max()
    print(f"today's prototypes rebuilt from the matrix: max difference {diff:.5f}")
    pred = verdicts(today, T, lead_today, margin)
    print(f"today, as configured: balanced {balanced(pred, y, cells) * 100:.1f} %")
    print(report(pred, y, lang, np.argmax(today, 1)))

    items = [[] for _ in MOODS]
    for m, mood in enumerate(MOODS):
        mine = [i for i, c in enumerate(cands)
                if c["mood"] == mood and (args.with_current or not c["idea"].startswith("current-"))]
        if args.granularity == "idea":
            by = defaultdict(list)
            for i in mine:
                by[cands[i]["idea"]].append(i)
            items[m] = [tuple(v) for v in by.values()]
        else:
            items[m] = [(i,) for i in mine]
    K = min(args.max_k, min(len(it) for it in items))
    seeds = [int(s) for s in args.seeds.split(",")]

    estimates = []
    for seed in seeds:
        acc, ks, _ = nested(S, G, y, lang, items, T, margin, K, args.folds, seed, args.lead)
        estimates.append(acc)
        print(f"nested cross-validation, seed {seed}: {acc * 100:.1f} % (k per fold {ks})")
    print(f"nested cross-validation: {np.mean(estimates) * 100:.1f} % ({min(estimates) * 100:.1f}–{max(estimates) * 100:.1f} %)")

    by_k = cv_by_k(S, G, y, lang, everyone, items, T, margin, K, args.folds, seeds[0], args.lead)
    print("cross-validated by k: " + " ".join(f"{k + 1}:{a * 100:.1f}" for k, a in enumerate(by_k)))
    k = largest_best(by_k)
    state = Grower(S, G, y, lang, everyone, items, T).run(k)[k - 1]
    sc = proto_scores(S, G, sets_of(items, state))
    lead = args.lead if args.lead is not None else best_lead(sc, y, cells, T, margin)
    pred = verdicts(sc, T, lead, margin)
    print(f"\nchosen: k = {k}, lead {lead}; on every passage balanced {balanced(pred, y, cells) * 100:.1f} %")
    print(report(pred, y, lang, np.argmax(sc, 1)))

    if args.explore:
        print("\nother temperatures and margins (lead chosen on training folds, nested by fold):")
        outer = folds_of(y, lang, args.folds, seeds[0])
        for t2 in [0.02, 0.03, 0.04, 0.05, 0.07, 0.1]:
            for m2 in [0.0, 0.05, 0.1, 0.2]:
                pred2 = np.full(len(y), -1)
                for f in range(args.folds):
                    train, test = everyone[outer != f], everyone[outer == f]
                    sc2 = proto_scores(S, G, sets_of(items, Grower(S, G, y, lang, train, items, T).run(k)[k - 1]))
                    pred2[test] = verdicts(sc2[test], t2, lead_for(sc2, y, lang, train, t2, m2, None), m2)
                print(f"  temperature {t2:<5} margin {m2:<5} {balanced(pred2, y, cells) * 100:5.1f} %")

    for m, mood in enumerate(MOODS):
        print(f"\n{mood}:")
        for j in state[m]:
            print("  " + " | ".join(cands[i]["text"] for i in items[m][j]))
    if args.rust:
        print()
        for m, mood in enumerate(MOODS):
            chosen = sorted(i for j in state[m] for i in items[m][j])
            print(f"/// {mood.capitalize()}: {len(state[m])} ideas.")
            print(f"pub const {mood.upper()}_ANCHORS: &[&str] = &[")
            for i in chosen:
                print(f"    {json.dumps(cands[i]['text'], ensure_ascii=False)},")
            print("];\n")


if __name__ == "__main__":
    main()
