using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Jellyfesh.Core;

namespace Jellyfesh.ViewModels;

/// <summary>
/// The bar Settings shows while looks are tried on the whole app (ADR-0046): "Trying a new look." with
/// what Keep does, Undo and Keep. Keep saves the trial, or opens the Pro sheet when it tries a Pro look
/// while Pro is off (the core keeps the trial once a code turns Pro on). Leaving the page or the
/// section that tried them undoes what was not kept.
/// </summary>
public sealed partial class TrialViewModel(ShellServices s, ProViewModel pro) : ObservableObject
{
    /// <summary>The core's Trial slice, as the page last heard it.</summary>
    public TrialState State { get; private set; } = TrialState.None;

    /// <summary>Looks are being tried: the bar shows.</summary>
    public bool IsActive => State.Active;

    /// <summary>"Trying a new look."</summary>
    public string Title => s.L.Get("Trial_Title");

    /// <summary>"Keep it, or Undo to go back.", or "Keeping it needs Jellyfesh Pro." (Keep opens the Pro sheet).</summary>
    public string Note => s.L.Get(TrialRules.Note(State) == TrialNote.NeedsPro ? "Trial_NeedsPro" : "Trial_KeepOrUndo");

    /// <summary>Undo went out (the button, or the page left): forms show the kept settings again.</summary>
    public event Action? Undone;

    internal void Update(TrialState state)
    {
        if (state.Version < State.Version || state == State)
        {
            return;
        }

        State = state;
        OnPropertyChanged(nameof(State));
        OnPropertyChanged(nameof(IsActive));
        OnPropertyChanged(nameof(Note));
    }

    /// <summary>Keep: the Pro sheet first when the trial needs Pro; the core keeps it once Pro is on.</summary>
    [RelayCommand]
    private void Keep()
    {
        if (TrialRules.Keep(State) == TrialKeep.ProSheet)
        {
            pro.Require(static () => { });
        }

        s.Send(new CoreCommand.KeepTrial());
    }

    /// <summary>Undo: the saved looks again.</summary>
    [RelayCommand]
    private void Undo()
    {
        s.Send(new CoreCommand.UndoTrial());
        Undone?.Invoke();
    }

    /// <summary>The page or section that tried looks was left without Keep: they go.</summary>
    public void Leave()
    {
        if (State.Active)
        {
            Undo();
        }
    }
}
