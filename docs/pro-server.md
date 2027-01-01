# The Jellyfesh Pro server

This guide is for whoever gives out Jellyfesh Pro codes. The Pro server signs
people's devices in, with a code or with an account (a name and a password),
keeps each of them to the number of devices it allows, and shows you in the
control panel where each one is used.

You don't have to have it. Without it, codes and their expiry dates work;
device limits, the list of devices and accounts don't.

It is one small program. It runs in one of two places: at Cloudflare, or on a
computer of your own that is always on, such as a NAS.

* [Choose where it runs](#choose-where-it-runs)
* [On Cloudflare](#on-cloudflare)
* [On your NAS](#on-your-nas): [before you start](#before-you-start), then
  [the free tunnel](#the-free-tunnel-tailscale),
  [a Cloudflare Tunnel](#a-cloudflare-tunnel) or
  [an address of your own](#an-address-of-your-own), and
  [starting it](#starting-it)
* [Tell Jellyfesh about it](#tell-jellyfesh-about-it)
* [Copies and updates](#copies-and-updates)
* [When it doesn't work](#when-it-doesnt-work)
* [What it keeps, and for how long](#what-it-keeps-and-for-how-long)
* [Changing things later](#changing-things-later)
* [For those who know Docker](#for-those-who-know-docker)

## Choose where it runs

**Our advice is Cloudflare.** It costs nothing, the control panel sets it up
with you in about ten minutes, and it goes on when your NAS or your internet
connection is off. Choose the NAS if you want the records at home.

| | On Cloudflare | NAS, free tunnel | NAS, Cloudflare Tunnel | NAS, your own address |
| --- | --- | --- | --- | --- |
| What it costs | nothing | nothing for private use; who sells codes needs a paid Tailscale plan | a domain (around 10 US dollars a year) | nothing, or a domain |
| What you need | a free Cloudflare account | a Tailscale account | a free Cloudflare account, and a domain on it | a name with a certificate that reaches your NAS from outside |
| The address | `https://jellyfesh-pro.NAME.workers.dev` | `https://jellyfesh-pro.NAME.ts.net` | a name of your domain | your own |
| Who can read what passes | Cloudflare | only your NAS | Cloudflare | only your NAS |
| Where the records are | in your Cloudflare account | on your NAS | on your NAS | on your NAS |
| A device's place in the panel | country and city | none | country, and city if you turn it on | none |
| While your NAS is off | it goes on | nobody can sign in; who is signed in keeps Pro for 14 days | the same | the same |

Three things to know before you choose:

* **Who sees the requests.** Tailscale passes the encrypted connection on and
  cannot read it: only your NAS can. Cloudflare can: with a tunnel as with a
  Worker, requests are opened at Cloudflare before they go on. Passwords are not in
  them either way: the apps send a key made from the password, which is good for
  this server and nowhere else.
* **Your privacy policy.** [`legal/PRIVACY.md`](https://github.com/ZodiaCALs/Jellyfesh/blob/main/legal/PRIVACY.md),
  section 4, has a paragraph for each way. Keep the one that fits and take the
  others out.
* **Choose first, then invite people.** A new server starts empty. If you move
  from one place to the other later, every device signs in again and accounts
  have to be made again. Codes and your list are not touched.

**Tailscale's free plan** is for non-commercial use only. If you sell codes, use
one of its paid plans or another way.

## On Cloudflare

The server runs on your own Cloudflare account. The free plan is enough: no
domain, no payment details. You do this once, on the **Server** page of the
control panel, under **On Cloudflare**. Each step there says where it stands and
has the links.

1. **Make a Cloudflare token.** **Open the Token Form** opens Cloudflare's own
   page with the name and the two permissions filled in (Account → Workers
   Scripts: Edit, Account → D1: Edit). Sign in, or sign up and confirm your email
   address. **Continue to summary** → **Create token**, and copy the token:
   Cloudflare shows it once. Then **Open Workers & Pages** and copy the
   **Account ID** under Account Details.
2. **Add two secrets on GitHub.** **New Secret** opens GitHub's form. Make
   `CLOUDFLARE_API_TOKEN` with the token, and `CLOUDFLARE_ACCOUNT_ID` with the
   account ID. Then **Check Again**. The token goes from Cloudflare to GitHub: never
   paste it into the panel or anywhere else.
3. **Deploy the server**: **Start the Deploy**, and wait until it says Done. The
   first deploy makes the database `jellyfesh-pro`, a workers.dev name if your
   account has none, and the server's own signing key, which stays in
   Cloudflare. (By hand: Actions → **Pro server** → **Run workflow**, on `main`.)
4. **Use this server**: choose **Use This Server**. The panel checks the address and
   the public key with the server itself, then publishes both in your signed
   list.
5. **Test the connection**: it runs by itself. Five ticks, and you are done.

Afterwards the workflow deploys the server again by itself whenever `server/pro`
changes on `main`. Go on with [what the apps do then](#tell-jellyfesh-about-it).

## On your NAS

Nobody has to open a port on the router for the first two ways. A small program
beside the server, the tunnel, keeps a connection open to Tailscale or
Cloudflare, and visitors come in through it.

### Before you start

1. **Is the server's image there for everyone?** Open
   <https://github.com/ZodiaCALs/Jellyfesh/pkgs/container/jellyfesh-pro-server>
   in a private window, where you are not signed in. If you see a page, go on. If
   you see "404":
   * It may not have been made yet: on GitHub, **Actions** → **Pro server** →
     **Run workflow**, on `main`. It takes a few minutes.
   * GitHub keeps a new package private. Signed in, open
     [the package's settings](https://github.com/users/ZodiaCALs/packages/container/jellyfesh-pro-server/settings).
     At the bottom, under **Danger Zone**: **Change visibility** → **Public**, type
     the package's name and confirm. Once is enough, and nothing in the image is
     secret.
2. **Docker on the NAS.** On Synology (DSM 7.2 or later), install **Container
   Manager** from Package Center; on QNAP, **Container Station** from App Center.
   Any other machine needs Docker with Compose 2. Its processor must be a 64-bit
   one (x64 or Arm64), as in every NAS of the last years.
3. **Two folders.** Make a folder for the server, and in it one named `data`. On
   Synology, in File Station: `docker/jellyfesh-pro/data`.

### The free tunnel (Tailscale)

[Tailscale](https://tailscale.com) joins your devices into a private network. Its
**Funnel** opens one address of it to everyone: the server's, and nothing else on
your NAS.

1. **Make an account** at <https://login.tailscale.com/start>, with a sign-in you
   have already (Google, Apple, GitHub, Microsoft). You don't need to install
   anything for it. What follows is done on its
   [admin console](https://login.tailscale.com/admin).
2. **Turn on certificates.** On the **DNS** page, **MagicDNS** must be on. Under
   **HTTPS Certificates**, choose **Enable HTTPS…**. Tailscale tells you that the
   names of your machines become public. The name will be `jellyfesh-pro`, which
   says nothing about you. This page also shows your **tailnet name**, such as
   `tail1a2b3.ts.net`: it is the end of the server's address.
3. **Allow Funnel.** On the **Access controls** page, open **Funnel** and choose
   **Add Funnel to policy**. (Or, under **Node attributes**, **Add node
   attribute**: the target `autogroup:member`, the attribute `funnel`.)
4. **Make a key.** **Settings** → **Keys** → **Generate auth key…**. Leave
   **Reusable** and **Ephemeral** off, then **Generate key**. Copy the key, which
   begins with `tskey-auth-`: it is shown once.
5. **Take the text for your NAS**: on the control panel's **Server** page, **On My
   NAS** → **Free Tunnel**, or
   [`tailscale.yaml`](https://github.com/ZodiaCALs/Jellyfesh/blob/main/server/pro/nas/tailscale.yaml).
   Put your key after `TS_AUTHKEY:`, in place of `tskey-auth-...`.
6. **[Start it](#starting-it)**, as below.
7. **Keep it signed in.** On the **Machines** page, `jellyfesh-pro` appears within
   a minute. Open its menu (**…**) and choose **Disable key expiry**. Without
   this, the tunnel stops after half a year.

The server's address is `https://jellyfesh-pro.` and your tailnet name, for
example `https://jellyfesh-pro.tail1a2b3.ts.net`. Open it in a browser: it
answers "Jellyfesh Pro server". It can take a few minutes until the new name is
known everywhere. Then go on with
[telling Jellyfesh about it](#tell-jellyfesh-about-it).

### A Cloudflare Tunnel

1. **A domain on Cloudflare.** In the
   [Cloudflare dashboard](https://dash.cloudflare.com), buy one, or choose
   **Onboard a domain** for one that you have. The Free plan is enough.
2. **Make a tunnel.** **Networking** → **Tunnels** → **Create Tunnel**. Name it
   `jellyfesh-pro`, then **Create Tunnel**. Of what the page shows next you need
   only the token, the long text that begins with `eyJ`. (You find it again on the
   tunnel's **Overview** tab, in the **Tunnel token** card.)
3. **Take the text for your NAS**: on the control panel's **Server** page, **On My
   NAS** → **Cloudflare Tunnel**, or
   [`cloudflare.yaml`](https://github.com/ZodiaCALs/Jellyfesh/blob/main/server/pro/nas/cloudflare.yaml).
   Put your token after `TUNNEL_TOKEN:`, in place of `eyJ...`.
4. **[Start it](#starting-it)**, as below. The tunnel's page then says **Healthy**.
5. **Give it an address.** On the tunnel's page, under **Routes**: **Add route** →
   **Published application**. **Hostname**: a name such as `pro`, and your domain.
   **Service URL**: `http://server:8787`, exactly so. **Add route**.

The server's address is `https://` and that name, for example
`https://pro.example.com`. Open it in a browser: it answers "Jellyfesh Pro
server". Two settings of the domain:

* **Bot Fight Mode** must be off: it turns away whatever is no browser, and so the
  apps. **Security** → **Settings** → **Bot traffic**.
* To see the city in the control panel and not only the country: **Rules** →
  **Settings** → **Managed Transforms**, and turn on **Add visitor location
  headers**.

Then go on with [telling Jellyfesh about it](#tell-jellyfesh-about-it).

### An address of your own

This way is for a NAS that already answers from outside under a name with a
certificate, for example through the NAS maker's own address service. It needs a
port open on the router (443) and a *reverse proxy*, the part of a NAS that takes
https requests and hands them on. A certificate you made yourself won't do: the
apps accept only those that every device knows, such as Let's Encrypt's.

1. **Take the text for your NAS**: on the control panel's **Server** page, **On My
   NAS** → **My Own Address**, or
   [`plain.yaml`](https://github.com/ZodiaCALs/Jellyfesh/blob/main/server/pro/nas/plain.yaml).
2. **[Start it](#starting-it)**, as below.
3. **Tell the reverse proxy.** On Synology: **Control Panel** → **Login Portal** →
   **Advanced** → **Reverse Proxy** → **Create**. Source: HTTPS, your name, port
   443. Destination: HTTP, `localhost`, port 8787. The name needs a certificate
   (**Control Panel** → **Security** → **Certificate**).
4. **Try it from outside**: open the address on a phone with its Wi-Fi off. It
   answers "Jellyfesh Pro server".

Then go on with [telling Jellyfesh about it](#tell-jellyfesh-about-it).

### Starting it

**Synology.**

1. **Container Manager** → **Project** → **Create**.
2. Project name: `jellyfesh-pro`. Path: the folder you made, `docker/jellyfesh-pro`.
   Source: **Create docker-compose.yml**. Paste the text.
3. **Next** until the end, without a web portal. It fetches the programs and
   starts them, which takes a minute or two.

**QNAP.**

1. In the text, write where your folder is in place of `./data`, for example
   `/share/Container/jellyfesh-pro/data:/data`.
2. **Container Station** → **Applications** → **Create**. Name it `jellyfesh-pro`
   and paste the text.
3. **Validate**, then **Create**.

**Any machine with Docker.** Save the text as `docker-compose.yml` in the folder,
and there:

```bash
docker compose up -d
```

**TrueNAS, Unraid, Portainer and others** have a page where you paste a compose
file too. There, write the whole path of your folder in place of `./data`.

## Tell Jellyfesh about it

On the control panel's **Server** page, under **On My NAS**, enter the server's
address and choose **Use This Server**. The page asks the server for its public
key, then publishes the address and the key in your signed list, and tests the
connection. Nobody has to install anything new.

**What the apps do then.** Jellyfesh v0.1.2 and later learn the server from the
list at their next launch. A code entered from then on signs its device in.
Someone whose code was entered before is asked once, **Sign In This Device**, with
what is kept, and has 14 days; then Pro waits until they do. Their music is never
affected. v0.1.1 and earlier don't know the server: they go on checking the list
and don't show in Sessions.

**Accounts** work from v0.2.0, as soon as the server does. On the panel's
**Accounts** page you choose who can make one (with a code, anyone, or only you),
make them yourself, and turn Pro on and off.

## Copies and updates

**Copies, on a NAS.** The folder `data` is everything: `pro.db` has the accounts,
who has Pro, the devices and the history, and `server-key` is the key the server
signs its answers with. Add the folder to your NAS's own backup (Hyper Backup on
Synology, Hybrid Backup Sync on QNAP). Keep the copies to yourself: they hold
people's names and addresses, and with the key anyone could pass for your server.

While the server runs there can be files beside them, such as `pro.db-wal` with the
last changes: a copy takes the whole folder.

To put a copy back: stop the project, empty the folder `data`, put everything of the
copy into it, start the project again. If `server-key` is lost, the server makes a
new one: choose **Use This Server** again, and every device signs in once more.

**Copies, on Cloudflare.** Cloudflare can put the database back to any minute of
the last 7 days (30 on a paid plan) by itself.

**Updates, on a NAS.** Starting the project anew takes the newest version. On
Synology: the project's **Action** → **Stop**, then **Build**. On QNAP: **Recreate**.
Elsewhere: `docker compose up -d` in the folder. The control panel tells you when
the server is older than it needs. The image is made anew every week, so an update
now and then brings the security fixes of what the server is built on.

**Updates, on Cloudflare**, come by themselves.

## When it doesn't work

On a NAS, look at the log first. On Synology: **Container Manager** → **Container**
→ the container → **Log**. Elsewhere: `docker compose logs`. There are two
containers, `server` and `tunnel`. The server says only that it started, where the
list is, and what went wrong.

| What you see | What to do |
| --- | --- |
| The project can't fetch `ghcr.io/…` ("denied", "unauthorized") | The image is private still: [make it public](#before-you-start) |
| "no matching manifest", "exec format error" | The NAS's processor isn't a 64-bit one: use Cloudflare |
| "Bind mount failed … does not exist" | The folder `data` is missing: make it beside the compose file |
| "It can't write in its folder" | The folder is closed to the server, or on a disk that is full or read-only |
| "holds no key of this server" | Put `server-key` back from a copy, or delete it and choose **Use This Server** again |
| "Its database … can't be used" | Put `pro.db` back from a copy. "a newer version of this server made it" means: take the newest version again |
| "the code list could not be reached" | The NAS can't reach `raw.githubusercontent.com`. Check its DNS server and firewall. Meanwhile it goes on with the last list it read |
| "the code list answered 404" | There is no list yet: make your first code in the control panel |
| "the code list was not accepted" | The image was made for other keys. Check the repository variable `JF_LICENCE_PUBLIC_KEYS`, then run the **Pro server** workflow |
| The tunnel's log says "invalid key" (Tailscale) | The key was used already or has ended: make a new one and start again |
| The tunnel's log speaks of "enable HTTPS" (Tailscale) | Step 2 of [the free tunnel](#the-free-tunnel-tailscale) is missing |
| The address opens on your own devices only (Tailscale) | Funnel isn't allowed yet: step 3 |
| The machine is called `jellyfesh-pro-1` (Tailscale) | An old one of that name is still there: delete it on the Machines page, then rename this one |
| It worked, then stopped after half a year (Tailscale) | Its sign-in has ended: make a new key, start the project again with it, and choose **Disable key expiry** |
| "Provided Tunnel token is not valid" (Cloudflare) | Copy the token again, whole, from `eyJ` to its end |
| Error 502 at the address (Cloudflare) | The route's Service URL must be `http://server:8787`, not `localhost` |
| Error 1033 at the address (Cloudflare) | The tunnel isn't running: look at its log |
| The app says to wait before signing in again | Too many wrong passwords for that name, or from that connection. It passes within 15 minutes; **New Password…** on the account's page ends the waiting for the name. Devices that are signed in are not affected |
| A browser opens the address, but the apps and the panel can't | **Bot Fight Mode** is on for the domain: turn it off |
| Every device in Sessions has the same address, such as 172.18.0.2 | `JF_PRO_BEHIND` in the compose file doesn't fit your way in |

On Cloudflare, the control panel's Server page says what the deploy said:

| It says | What to do |
| --- | --- |
| Not set at the last run | Make the secret that is named (step 2), then deploy again |
| `CLOUDFLARE_API_TOKEN` | The token is mistyped, has ended, or lacks a permission: make a new one (step 1), replace the secret, deploy again |
| `CLOUDFLARE_ACCOUNT_ID` | The ID isn't the account's, or the token is for another account: copy it again |
| `No workers.dev name` | Open Workers & Pages in the Cloudflare dashboard once and choose a name, then deploy again |
| `JF_LICENCE_PUBLIC_KEYS` | Set that repository variable ([docs/github.md](https://github.com/ZodiaCALs/Jellyfesh/blob/main/docs/github.md)) |
| `The server did not answer` | A new address can take a few minutes: deploy again |
| Not Answering | Choose **Test Again**; if it stays, look at the Worker in the Cloudflare dashboard, or deploy again |

## What it keeps, and for how long

| What | How long |
| --- | --- |
| For each account: its name, a fingerprint of the key that the app makes from the password (never the password), who made it, whether it has Pro and until when, its device limit, the code joined to it, whether its password is one you made, whether you blocked it, your note (sealed, so that only you can read it), when it was made and last used | until the person or you delete it; an account without Pro that nobody used for a year is deleted by itself |
| For each device signed in: its random ID, platform, system and model, the Jellyfesh version, the first sign-in and the last check | 90 days after its last check, or after it was signed out |
| The address it came from, and the place where the way in gives one | 30 days |
| The history of each code and account, and how often each was used on each day | 90 days |
| Against guessing: for a wrong password, a fingerprint of the name that was tried and the address; for an account made, the address | a day |

Once a day, at 03:23 UTC, it deletes what is past its time (a NAS that is off then
does it when it is on again). Deleting a code or an account deletes its records at
once; your copies of the database hold them as long as you keep the copies.

When someone asks to have a device removed, choose **Sign Out** beside the device on
the code's or the account's page. Someone with an account can do that in the app,
and delete the account there.

On Cloudflare's free plan there is room for 100,000 requests and 100,000 written
rows a day; each launch of an app uses one request and a few rows.

## Changing things later

**Another address, the same server.** If only the address changed (another
workers.dev name, another domain, another tailnet name), choose **Use This Server**
again: devices that are signed in follow by themselves.

**Another place.** A server on another Cloudflare account, or on a NAS after
Cloudflare, starts with an empty database and a new key. Every device is asked once
more to sign in, and accounts have to be made again. From one NAS to another, take
the folder `data` along and nothing changes.

**A new key.** The server keeps its key for good. Change it only if it leaked.

* On a NAS: stop the project, delete `data/server-key`, start it, and choose **Use
  This Server**. Every device signs in once more.
* On Cloudflare, without anyone noticing: make a pair with `cargo run -p
  jf-licence-tool -- keygen --key-id 2 --out ~/keys/jellyfesh-pro-server-2.key`. On
  the Server page, **Enter Them by Hand…**: the same address, and both public
  keys, `1:…,2:…`. Then set the secret `JF_PRO_SERVER_SIGNING_KEY` to `2:` followed
  by the key file's 64 hex digits, and deploy again. Once most devices have checked
  in, name the new key alone.

**Stopping the server.** **Stop Using This Server…** on the Server page. Apps go back
to checking the list, and accounts stop working. Then delete the project and its
folder on the NAS, and the tunnel or the machine at Cloudflare or Tailscale; or the
Worker `jellyfesh-pro` and the database of that name in the Cloudflare dashboard.

## For those who know Docker

**The image** is `ghcr.io/zodiacals/jellyfesh-pro-server`, for x64 and Arm64: `latest`,
and one tag for each version, such as `0.2.0`. By itself it runs as the user `node`
with the volume `/data`, and listens on port 8787 without https. The compose files
start it as root for one thing: it makes itself the owner of the folder `data`, or
becomes the user who owns it, before it opens anything.

**Settings**, all optional:

| Variable | What it sets | Without it |
| --- | --- | --- |
| `JF_PRO_BEHIND` | which header says who a visitor is: `tailscale` or `proxy` (the last address of `X-Forwarded-For`), `cloudflare` (`CF-Connecting-IP`, `CF-IPCountry`, `CF-IPCity`) | the connection's own address; no header is believed |
| `LIST_URL`, `LIST_KEYS`, `ADMIN_ORIGINS` | where the signed list is, the public keys that sign it, and the address of the control panel's site | what the repository's variables said when the image was made |
| `JF_PRO_DATA`, `JF_PRO_PORT` | the folder and the port | `/data` and `8787` in the image; `data` and `8787` without it |

**Without GitHub's registry.** Each release has
`Jellyfesh-<version>-Pro-Server.zip` with the same server as one file,
`jellyfesh-pro-server.mjs`, the three compose files and this guide. Put the file
beside the compose file, and in the compose file replace the lines `image:` and
`pull_policy:` of `server` with

```yaml
    image: node:26-alpine
    command: node /app/jellyfesh-pro-server.mjs
```

add `JF_PRO_DATA: /data` under its `environment:`, and under its `volumes:`

```yaml
      - ./jellyfesh-pro-server.mjs:/app/jellyfesh-pro-server.mjs:ro
```

**Without Docker**, with Node 22.16 or later: `JF_PRO_BEHIND=proxy node
jellyfesh-pro-server.mjs`, which keeps its records in the folder `data` beside where
you start it. Put https in front of it, and let your system start it again after a
restart.

How it is made, and its decisions: `server/pro/README.md`, ADR-0043, ADR-0054,
ADR-0057 and ADR-0058.
