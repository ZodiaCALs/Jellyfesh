using Jellyfesh.App.Shell;
using Jellyfesh.ViewModels;

namespace Jellyfesh.App.Views;

/// <summary>For You: it asks the core for the shelves whenever it appears; nothing polls.</summary>
public sealed partial class ForYouPage : JfPage
{
    public ForYouPage()
    {
        ViewModel = AppHost.App.CreateForYou();
        PageModel = ViewModel;
        InitializeComponent();
        Shelves.Model = ViewModel.ForYou;
    }

    public ForYouViewModel ViewModel { get; }
}
