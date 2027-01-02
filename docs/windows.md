# The Windows app (v0.0.6)

WinUI 3 (Windows App SDK 2.6.5) in C# on .NET 10 (LTS), over the Rust core through
the hand-written `Jellyfesh.Ffi` binding ([`ffi.md`](ffi.md)). Windows 10 1809
or later. Everything except XAML and WinUI builds and is tested on any OS.

## v0.2.0: the window's own frame, movement, words one by one, and long lists

### The window's corners

The panels stand 12 epx from the window's edges with corners of 24, so the window's corners are 36:
concentric (`Drawing/WindowOutline`; Customize's Corners changes the panels' part). Windows 11 rounds windows
by 8 and Windows 10 not at all, so the app draws the window's frame (`Platform/RoundFrame`).

* **The window is clear and its content gives it its outline**, as the mini player's is (`Platform/ClearWindow`):
  a `SystemBackdrop` that draws nothing, blur behind an empty region, and `Root.CornerRadius`, which cuts
  everything the window shows with smooth edges. `WindowEdge` is its one thin edge.
* **To Windows it stays a window with a title bar and a sizing frame.** Its style is as it was; `WM_NCCALCSIZE`
  gives all of it to the content, and `WM_NCHITTEST` says what each point is, so Windows itself moves, sizes, snaps
  and animates it, shows Snap Layouts over Maximise and opens its menu. `InputNonClientPointerSource` passes that
  question on only for its Caption regions: `Shell/TitleRegions` gives it the title bar's row and the whole outline
  (6 epx inside it, along the arcs in steps), and takes out what the content needs there (Back in the window's round
  corner only in its circle). The Windows App SDK's title bar puts its own regions back at times; then they are set
  again.
* **Nothing of Windows' frame may be drawn.** The compositor draws none for it (`DWMNCRP_DISABLED`), or its square
  shadow shows round the corners; then Windows' themes would, and give the window a region that cuts its upper
  corners: they are off for it too (`SetWindowTheme`).
* **The buttons are the app's** (`Views/CaptionButtons`): round, in the title bar's row, with Windows' names, the
  red of Windows' Close under the pointer, and each takes the pointer up to the window's edge. They are no Tab stops, as
  Windows' are not. The mouse comes as a pointer (`WM_NCPOINTER…`) where WinUI has asked for that and as
  `WM_NCMOUSEMOVE` too; `WM_NCMOUSELEAVE` comes while the pointer is still on a button, so the frame looks where it is.
  A double click on the title bar arrives as two single ones: the frame counts them.
* **The shadow** (`Platform/WindowShadow`, drawn by `Drawing/WindowShade`) is four windows of its own around the
  window, which no click meets. It comes once the window stands: Windows moves a window into its place for a moment.
* **Sizing.** Windows gives the window its size at once and the content is drawn a frame or more later. Under the
  content the window's own surface therefore has the sky's colour in the new outline (`Platform/WindowGround`), and
  while a person sizes it the window is cut to that outline (`SetWindowRgn`), or a window that gets smaller would cut
  the content square.
* **Square** while it is maximised or snapped (`IsWindowArranged`), as every window.
* **High contrast**, or a window the compositor does not blend, has Windows' own frame and buttons.
* A dialog's scrim is a popup over all of the window, its clear corners too: `th:WindowCorners.Follow` cuts it.
* **Desktop Lyrics** is a clear window too, a sheet of glass with the panels' corners (`Shell/DesktopLyricsWindow`),
  sized by its edges as the mini player. Locked it is a layered window, and its corners stay clear. **The start-up
  error window** has the main window's frame, or Windows' where that cannot be made.
* The smoke test (`Shell/SmokeWindow`) asks Windows what each kind of point is, moves and sizes the window by every side
  and corner, maximises, snaps and minimises it, points at its buttons, opens its menus, turns high contrast on and off,
  and pictures the corners four times as large and the frames of a quick sizing.

### Customize's Corners, Text Size and Density

`Theming/LookResources` has the radii, type sizes and row heights as the application's resources (`JfRadiusLg`,
`JfType13`, `JfRowHeight`), and XAML names them with `{ThemeResource …}`, never with a number or `{th:Token}`
(`ShapesAndXamlTests` looks). WinUI looks a theme resource up again when an element's theme changes and when it comes
into a window, so for another look the values are written and the window's theme is changed and changed back, which shows
nothing. What is made in code takes a style (`JfCoverFrameStyle`, …); what is worked out in code (Now Playing's stage, the
cover grid, the top bar's fit, the lyrics) follows `AppViewModel.Look`. Circles and capsules stay what they are.

### What moves (ADR-0056)

`Drawing/Movement` says for each part of the app how it comes and goes, as plain data (`MovementTests` against the
shared contract), and `Controls/Motion` plays it on the compositor: opacity, scale and translation, nothing that is laid
out. Each kind of movement has a class of its own beside it: `Stage` (a page that opens from a cover), `PageCover` and
`PlayerCover`, `Cascade` (the first rows of a list), `RowGlide`, `Lift` and `Presses` (covers and buttons under the pointer),
`Glide` (the marks of places, tabs and choices), `SongMoves`, `Pop` (hearts), `Sheets`, `Grow` (menus and popovers).

* **Springs are key frames.** The compositor's own springs are stepped once a frame: at 30 frames a second they are
  another spring, and on a busy PC they jump. `Spring.Curves()` has the same spring as pieces of 43 ms, each a cubic Bézier curve,
  within a quarter of a hundredth of the true one (`MovementTests`).
* **What comes waits for its first frame.** The compositor's clock runs while the window's thread makes the first frame
  of a page, a dialog or a menu, and that can take longer than the movement, which would be over when it shows. `Motion.AfterFrame` starts
  it with the next one; until then the part is there and unseen. It gets its opacity back just before it moves: WinUI leaves what has
  none out of the picture, and an animation alone does not have it drawn again where it has a visual of its own, as a dialog's
  sheet has for its shadow. The sheet showed only once its fade was over.
* **A movement turns round where it is**: it starts from the value the property has, not from its beginning. Its speed is lost
  there, which WinUI cannot say.
* **A card's cover** is carried by a picture of its own in a layer over the pages and under the player. WinUI's connected
  animation runs on while the page is made and shows the frame the cover goes to, which is empty until the
  page's larger picture is decoded. The player's cover into Now Playing is WinUI's, as both are there all the time.
* **WinUI's own movements are off** where ours are: page transitions, list items' theme transitions, the flyouts' and the dialogs'.
* **A dialog** (`Sheets`) is in a popup that only the list of open popups gives. Its transitions are taken away in `Loading`, as WinUI sets
  them up with the first layout. It goes before it closes: `Closing` waits for the sheet, 0.4 s at most, as nothing moves in a window that
  is minimised. What moves has no `RenderTransform`: WinUI throws when it is asked for both (the sheet had the one of WinUI's template).
* **One dialog takes another's place** (`ShellPlatform.ShowGuideAsync`: the question before Delete Account, a sign-in from the plugin guide).
  WinUI has one at a time, so the first goes, and does not come back before the second has been there.
* **A menu** goes at once: WinUI takes it out of the window as it closes. Behind a solid one there is no acrylic of Windows', which
  showed round it while it grew.
* **Rows** (`RowGlide`) are measured against the one the list keeps in its place: scrolled down, nothing glides for what goes above.
* `Motion.Moving` is what the setting, Windows' animation effects and Reduce Motion and Transparency come to.
  Where Windows' effects are off, everything changes at once and Settings says so.
* **The smoke test** (`Shell/SmokeMotion`) takes a strip of twelve moments through each main movement and reads in numbers how a
  sheet and a menu come and go, in slow motion, as CI's computer has no graphics card and draws a frame in some 50 ms then.

### Words one by one, and the lyrics' menu (ADR-0051, ADR-0059)

* **A line is laid out once** (`Controls/SungText`), sung or not, as before. What is new is who draws the line being sung:
  `Controls/SungWords`, from that layout. A second text block that nobody sees has the line once more; its alpha mask is the letters'
  shape, each word is a sprite that shows its part of it in the line's ink and in the lit one, and the edge between the two is a
  gradient that runs through the word while it is sung. Rising and growing are the word's and the letters' own
  scale and translation. `Drawing/WordByWord` has the times and the curves, with tests.
* **The whole line's animations are handed over at once**, when it begins: no code runs per frame or per word. A
  seek, a pause or another speed hands them over anew.
* **Where the letters are** comes from `TextPointer.GetCharacterRect`, which answers only once the text block was asked for its
  `ContentStart`; before that every letter is at 0. Rows, right-to-left text and ligatures are `Drawing/TextRows`' matter.
* **The lines glide** to the next one on the spring, each a little after the one above it, and the one that was sung fades to its
  rest. With Word by Word off, or without times for words, the line is lit as a whole; Estimate the Words spreads a line's time over them.
* **The menu** (Aa, `Views/LyricsLookMenu`) stands beside the lyrics, over the artwork, so that each change shows on them. Its rows and
  those in Settings › Appearance › Lyrics are one view model (`LyricsLookViewModel`). The list of fonts has Jellyfesh's five and
  this PC's families, each in its own letters; only the rows in view are made.
* **The smoke test** (`Shell/SmokeWords`) films words that come quickly, words that are held in Latin, Chinese, Japanese and
  Korean letters, sizes from 60 to 200 %, dark and Calm, and fails when a sung letter is no darker than one to come.

### Long lists

Songs, a playlist, a source's liked songs: thousands of rows, scrolled past at a few rows a frame. What a row costs the
window's thread decides whether frames are dropped, and what else happens meanwhile whether it hitches.

* **A song's row is one panel** (`Controls/SongRow`) that puts three texts, a cover and a heart where they go: 16 elements with
  its container instead of 59. Nothing in it is bound part by part, the same words again cost nothing, and its play button, More and the level
  glyph are made when the row is first pointed at or plays.
* **The other rows** (queue, artists, albums, playlists, a source's entries, downloads) have the place of their More button
  (`Controls/RowMore`); the button itself is eight elements and is made when a row is first pointed at: 12 in place of 20.
* **Lists inside a page** (a source's liked songs, what a search found) are `Controls/RowList`, which makes the rows in view.
  A `ListView` inside a `ScrollViewer` made all of them.
* **A page follows only what it shows** (`PageViewModel.Shows`, the core's `library_revisions`). A song played and a heart
  change the library too, and every one of them had the page read its whole list again as a new one. What did change is read again into
  the rows that are there (`PagedList.Renew`, `Collections/Rows`), the pages in view first, so nobody loses their place, and
  `RowGlide` shows what came and went.
* **The queue** says its next 50 entries; those paged in after them stay while it goes on (`QueueViewModel`, `Rows.Follow`) and are
  read again in their places. They were dropped at every new song, which took whoever had scrolled down back to the top.
* **Hearts** are one question for a page (`ViewModels/Hearts`), and one again for all rows when a heart was given elsewhere.
* **Covers** (`Controls/Artwork`) are decoded as large as they are shown on the sharpest screen there is, not for 200 %.
  WinUI lets a picture's pixels go a second after the last element that shows it has left the window and decodes it again
  for the next one, so rows scrolled back to, and the page that Back returns to, were grey for a moment: the last ones stay, in a
  collapsed panel of the window, up to 48 MB. A source's cover whose rows have all been scrolled past is not fetched
  (`ThumbnailService`, the core's `forget_source_artwork`).
* **.NET's full collections stay out of what moves** (`Platform/FullCollections`). WinUI's .NET projection tells the collector of
  a thousand bytes for every reference to one of WinUI's objects, and once those are 4 MB, or a third of .NET's heap, .NET collects
  everything: every few thousand references, which is about once a second while the window is sized. A full collection asks every WinUI
  object for what it refers to, on the window's thread, and no frame is made for 50 to 150 ms. A block of 96 MB that nobody writes to (so
  Windows gives it no memory) makes that third ten times as large, and a collection is asked for when the window has come to rest.
* **The next song's cover** is fetched and decoded while the one before it plays (`PlayerViewModel.NextArtworkUri`), so it comes with it.
* **How a long list scrolls** is measured in the smoke test's timed run (`Shell/SmokeScroll`) with a library of 3,000 songs: 8 rows a frame,
  which is a fast throw, and one in two frames, each with the time of a frame, the window's thread in it and .NET's collections. Runners
  differ about threefold, so a row is also counted in plain lines of text measured on the same runner. What does not depend on the runner is
  held to: a song's row has 18 elements at most, a source's 3,000 liked songs make only the rows in view, and a queue that is
  scrolled down stays where it is when the next song begins.

CI's runners have no graphics card, so more than half of such a frame is drawing. Before and now, 3,000 songs at 8 rows a frame (the
runners before were a third faster):

| | Before | Now |
| --- | --- | --- |
| 95 % of the frames within | 43–46 ms | 35 ms |
| The longest frame | 189–255 ms | 37 ms |
| The window's thread a row, in plain lines of text | 92 | 49 |
| A playlist of 3,000, the longest frame | 156–171 ms | 38 ms |
| The window sized on Songs, 95 % of the frames within | 109–216 ms | 80 ms |

### The language, the proxy, accounts and on-device models

* **Language** (ADR-0055): WinUI reads its strings once, as the app starts, so a change shows **Restart Now** under the choice
  (`LanguageViewModel`): Jellyfesh ends and comes back in the new language with its window where it was. System follows Windows' list
  of languages (`Formatting/AppLanguages`). The smoke test restarts once into Traditional Chinese.
* **Proxy** ([`proxy.md`](proxy.md)): with System the core asks for each address what Windows says (`Platform/SystemProxies`), which .NET
  reads, with a setup script where there is one, and follows when it changes.
* **Accounts** ([`accounts.md`](accounts.md), ADR-0057): `AccountSignInDialog` and `AccountDialog` over their view models. A
  password is in its field and in the command that carries it, in no setting, log or state. The other ways (Make an Account…,
  Enter Code Instead…) stand above the dialog's buttons, as WinUI has those last.
* **On-device models** ([`models.md`](models.md)) are listed in the cards of AI Lyrics and AI Sorting: a round mark
  for the one in use, arrows from row to row, a question before a download.

## v0.1.2: one shape for every button, lyrics that stay still, and new parts

### One shape for every button

[`ui.md`](ui.md), "Buttons (v0.1.2)", has the design: one shape and one size for each kind.

* **`Styles/Buttons.xaml` is the one place.** Its head comment lists every kind: capsules for
  words, circles for icons, a capsule track with a capsule thumb for choices, and an implicit style
  that makes every `ComboBox` a capsule. A view names a kind and gives no height, width, padding,
  radius, type or icon size. An icon (`Controls/StrokeIcon`) takes its size from its button's kind
  (`StrokeIcon.Drawing`, set by the style). `ButtonStylesTests` reads the XAML: the sizes against the
  design's table, every button of the views and of the code by its kind, and that every `Jf*` and
  `Icon*` key the app names exists, which otherwise shows only when the page opens.
* **Touch.** `Controls/TouchReach` in the templates gives a finger 44 epx where the shape is
  smaller. WinUI's own help for touches beside a control works only in a CoreWindow, not in a
  desktop app. It is there only on PCs with a touch screen, and outside the rounded element, which
  clips its children.
* **Why there were ovals.** `Theming/Corners` kept what it knew about an element in a table keyed by
  the element's managed wrapper. .NET collects the wrapper of an element nothing in the app refers
  to (no `x:Name`, no `x:Bind`); after that the next change of size drew the 999 it was given, which
  WinUI turns into an ellipse. Named and bound buttons kept their wrapper and their capsule. Now the
  element's own handlers hold it. Do not key state by a wrapper: put it in an attached property or
  in a handler the element holds.
* **The guard.** The smoke test (`Shell/SmokeShapes`) collects garbage before each page is laid out,
  resizes the window, walks everything that is drawn and fails when a corner reaches further across
  than down (`Drawing/CornerFit.IsRound`), naming the element. A square with too large a radius is a
  circle and passes. It looks at the focus rings too: WinUI's radio buttons keep theirs 7 epx away at the
  sides and 3 above and below, an oval around a circle, so every style of one sets `FocusVisualMargin`.
* **A style of a WinUI control has a template or a `BasedOn`.** One with neither falls back to the look
  the control had before WinUI 2.6: a switch 154 epx wide with a thick edge, a grid with 10 epx below its
  rows. `ButtonStylesTests` holds every style to it, and looks for every design token the app names.
* **A shelf** of covers is a `JfShelfStyle`: it begins 4 epx before and above them, or its edge would cut the
  focus ring, which WinUI draws 3 epx around a tile.
* **A setting whose control is wide** is a `SettingRow` (`Controls/Primitives.cs`): the control at the
  row's end, or under the words where that would leave them less than 200 epx.
* **What WinUI draws itself** follows the theme: switches, round marks, check boxes, sliders and
  progress take the accent (`ThemeBrushes`), dialogs are the app's sheet with its buttons
  (`Styles/Dialogs.xaml`: WinUI's own template fills the button Enter presses, a Cancel too, with an
  accent rectangle no resource changes), the title bar's Back is the app's round button (WinUI looks
  its style up as `TitleBarBackButtonStyle`) and shows while there is a page to go back to. A dialog opens in a
  popup, which has Windows' appearance and accent: `ShellPlatform.ShowAsync` gives it the window's theme and
  the same colours (`ThemeBrushes.ApplyToControls`).
* **What an `x:Bind` function is given is never null.** The code the XAML compiler makes does not call the
  function again when its argument becomes null, so a note that went left its line behind, empty. A view model
  says an empty string there, or has a bool beside it; `BindingsTests` looks at every use.
* **Windows' own text size** makes every font larger, small ones more than large ones, and leaves a line's height as
  it was set. Where one is set (the lyrics, the mini player's lines) it is for the font as it shows
  (`Theming/TextScale`, `Drawing/TextSizes`).
* **Notices** (`Views/NoticePanel`) stand on the app's glass in the middle of the title bar's row,
  clear of titles and buttons (under the top bar, and under the title bar when there is less than 240 epx
  between its buttons), whatever they say, in place of the coloured InfoBars. A source's list on its way uses
  the same panel (below). **Switches** are rows (`Controls/SwitchRow`): what it does on the left, the switch at the end.
* **The sidebar's rows** (`Drawing/SidebarRows`) are one distance apart, Open Files… and Settings
  too, and get lower together in a low window so that every place stays in sight; lower still what
  shows of the places ends with a whole row.

### Lyrics that stay still

* **One layout.** `Controls/SungText` is the text of a line wherever one shows. One `TextBlock` lays
  it out, sung or not; being sung is colour only. What is sung and what is to come are
  `TextHighlighter`s in that block, which change nothing of its layout. The word being sung is left
  out of it (a transparent highlighter) and drawn by copies of the same block, clipped to their side of the edge;
  a compositor animation slides the clips. Where the word stands comes from
  `TextPointer.GetCharacterRect` (`Drawing/LyricText`: which characters are a word's, its part in each row,
  which way it fills). v0.1.1 swapped the line for one block per word, whose trailing spaces a text
  block's measure leaves out: words ran together, the line broke elsewhere and covered its translation.
* **Changes of colour** cross over in dur-2: the text in its old colours fades out while it fades in
  in the new ones, one opacity animation each.
* **What is current**, in the pauses too, is the core's rule (`ILyricsCursor.Place`).
* **The edges** fade into the backdrop (`Controls/EdgeFade`): the backdrop is drawn once more over
  the pane's top and bottom (`CompositionVisualSurface`), through a gradient mask. The text
  itself never goes through a picture, so it stays crisp at every scale and scrolls as before. The pages
  go away behind the player bar the same way (`MainWindow`, `PageEdges`).
* **Gradual Change** (ADR-0051; Settings › Appearance › Lyrics, a tried look, on by default): a line's
  colours change over 600 ms instead of dur-2, a word fills with an edge of 0.8 em (`SungText.Edge`:
  a few more copies of the block, each in one step of the colour, whose clips slide together), and the
  lines fade out over 24 % of the pane at its top and bottom instead of 12 %. The lyrics bar, the mini player
  and Desktop Lyrics follow it for the word's edge. `LyricsLook` has the three rules.
* **Desktop Lyrics' window** has the app's `RequestedTheme`, as every window beside the app's needs one: the lines
  have the app's colours, and the glass is Windows' light or dark otherwise.
* **The next song's lyrics** may come up to a minute after it has begun (ADR-0053). Until the slice has
  the song's `uid` the pane is empty (`LyricsPresenter.IsWaiting`): the last song's lines are gone, and
  "No Lyrics" shows only once it is known.
* **A line is a button** (`Controls/LyricLineView`): it plays from there, also when paused, and
  brings the lyrics back to the music. A press that moves more than 6 epx is no click. Tab comes to
  the line being sung, the arrows go from line to line, Enter plays from it, and a click takes no
  focus, so Space goes on playing and pausing.
* **The smoke test** (`Shell/SmokeLyrics`) plays a song with everything lyrics can have, takes a
  picture of each state, and fails when a line's height or letters move while it is sung, when a drag
  plays, or when a click or Enter does not play from its line. It points, clicks and types with the
  desktop's own mouse and keyboard (`Shell/SmokeDesktop`).

### The places in a top bar or an icon rail, and Compact Home (ADR-0050)

* **`ViewModels/ShellLayout`** says where the places are: the phone's tabs under 761 epx, else what
  Settings › Appearance › Layout › Navigation says, tried like every look. `MainWindow.ApplyLayout` follows.
* **The title bar is the app's own element**: what takes the pointer in it is told to
  `InputNonClientPointerSource` (`Shell/TitleRegions`; "The window's corners", above), again after every
  layout that moves one, and no longer once the window closes.
* **The top bar** (`Views/TopBar`) stands in the title bar's row, short of the window's buttons. What
  fits is `Drawing/TopBarFit`'s: the field gives up width first, then the names fold away, all at once,
  then the icons and their targets get smaller. With the caption buttons beside it the names need a window
  of about 1,450 epx in English. Back (dimmed when there is no page to go back to) and Refresh are in it.
* **The icon rail** is the sidebar's panel, 68 epx wide, with the places as circles.
* **Compact Home** (`Controls/CompactShelf`): a `GridView` of small rows filled column by column;
  `Drawing/CompactGrid` says how many columns and rows. The smoke test counts that each row shows.
* **Now Playing in a low window**: the artwork gives way until two lines of title, the artist and the
  heart have their room (`Drawing/NowPlayingStage`).

### The mini player's window (ADR-0049)

* **A window of its own** (`Shell/MiniPlayerWindow`, `Views/MiniPlayerView`) in place of v0.0.8's compact
  overlay. The app's window is minimised meanwhile, so that its button and its thumbnail buttons stay in
  the taskbar; clicking that button brings it back and closes the mini player. Closed by the person with
  Open When the Window Is Closed on, closing the mini player quits.
* **Clean edges.** The window draws nothing of its own (`Platform/ClearWindow`): a `SystemBackdrop` that
  draws nothing, no frame (`WM_NCCALCSIZE`: a tool window keeps 3 px of one otherwise), an erased background with
  no opacity, and blur behind an empty region. What shows is XAML: acrylic in the shape
  (`SystemBackdropElement`), Rounded, Square, Capsule or a circle, anti-aliased. The clear corners still take a
  click, and there is no shadow. A backdrop of one's own overrides `OnDefaultSystemBackdropConfigurationChanged`:
  WinUI's fails without a target when the theme or the active window changes, and that ends the app.
* **Its lengths** are the core's (`Core/MiniWindow`, checked against the contract); `Drawing/MiniPlaces`
  says where its parts stand, `MiniEdge` what a drag at its edge does, `MiniDesktop` where it opens on
  which display and at which scale, `EdgeHiding` when it slides past the screen's edge and comes back at
  its tab: at an edge it came to by itself (it opened there, or its display went) it shows until the person
  has been at it. It keeps its place in the device's preferences.
* **Its lines** are 1.2 em high, as the core's rooms are made for them; with Windows' larger text the line being
  sung takes the artist's place, and larger still the title is alone (`MiniPlaces.LinesIn`).
* **One menu** (`Shell/MiniPlayerMenu`) with Settings' choices (`MiniWindowViewModel`).

### The shortcut keys (ADR-0052)

See "Keys". Customize's rows are fields of the kind `Shortcut` in its settings form
(`Settings/ShortcutField`): one listens at a time (`ShortcutRecorder`), the window gives it every key
press, and the core says what comes of each. A click elsewhere, the window losing the focus and leaving the
page or its section stop it.

### What opens by itself

`ViewModels/ByItself` has the order: the welcome guide until it has been seen, the plugin guide once
after it (ADR-0048), Sign In This Device while the core prompts for it (ADR-0054). `MainWindow` opens the next
one when it is free: 400 ms after it has loaded, a dialog or a file picker has gone, or the core has something
new, and not under the opening animation, in the mini player, or while Now Playing is on its way. None opens
in a smoke test, which opens each as a step.

* **Enter goes on from both guides** (`DialogParts.BeginAt`): WinUI gives a dialog's first focus to the first thing
  in it that takes it, a link or Skip, as the dialog's parts load. That is before `Opened` or after it, so the
  focus is led to Continue on its way instead of moved in `Opened`.
* **The plugin guide** (`Views/PluginGuideDialog`): its controls are bound to a `SettingsViewModel` of its
  own, so they are Settings'. WinUI has one `ContentDialog` at a time, so the guide steps aside for a
  sign-in or the question about unofficial plugins and comes back as it was (`ShellPlatform.ShowGuideAsync`).
* **Sign In This Device** (`ProDialogs.ShowSignInAsync`, `SignInDeviceViewModel`): closing it in any way is
  Not Now. When it opened by itself it takes no Enter in its first second.

### The opening animation (ADR-0047)

`Controls/OpeningCover` over the whole window: composition visuals in the icon's own canvas (ellipse and
line geometries whose ends are trimmed), every part started at once with its own delay, so that loading does
not make it stutter. `Drawing/Opening.cs` has what is worked out of the `opening` tokens and the name's
outlines, which a test holds to `design/brand/wordmark` (WinUI's SVG images do not draw its mask). The
core's settings are read before the window shows, so no copy of them is kept for the start. Not in smoke
tests but as a step of their own.

### Long lists from busy sources (ADR-0053)

`GatheringViewModel` words the notice of a source's list ([`busy-sources.md`](busy-sources.md)): the count
with Cancel, under it what the list waits for, and when it ended early how many songs are in the queue, with
Load the Rest. That one goes by itself after 10 s, unless the pointer or the focus is on it.

## v0.1.1 hotfix: icons, corners, Home and a quicker start

From the owner's screenshots of v0.1.1 on Windows, and macOS's code, the visual reference:

* **Icons inside buttons** (`Controls/StrokeIcon`): a glyph drew only with a Foreground of its
  own. WinUI hands an inherited Foreground down without telling the elements below, so the
  player bar's shuffle, previous, next and repeat, the sidebar's Open Files… and every other glyph
  that took its button's colour drew nothing. Once loaded, a glyph without its own Foreground
  follows the nearest ancestor that sets one (the button template's ContentPresenter, or the
  control) and redraws when it changes.
* **No shortcut tooltips:** WinUI showed an element's first keyboard accelerator as a tooltip
  under the pointer ("Space" over Settings, "Esc" over the lyrics). Every element with
  accelerators sets `KeyboardAcceleratorPlacementMode="Hidden"`; a portable test reads the XAML for
  it (`ShapesAndXamlTests`).
* **Corners as macOS draws them** (`Theming/Corners`, `Drawing/CornerFit`): WinUI keeps a corner
  within half the width across and half the height down separately, so r-full (999) on anything
  but a square was a flat ellipse whose clip cut what was inside (the Theme and Backdrop tiles,
  the Customize… row's highlight, the quality badge, the seek line). `th:Corners.Fit="True"` keeps
  the radius an element is given and draws at most half its shorter side, as SwiftUI does: the
  styles with large radii set it, as do the templates' full-radius parts and the pages'
  badges. A portable test checks that every full radius in the XAML is fitted. (How it could still
  draw ovals: v0.1.2, above.)
* **Settings › Appearance as on macOS** (the details the Linux and web apps settled too): Theme
  and Now Playing Backdrop are pictures (72 by 48, r-md) in rings (`Controls/ChoiceRing`, r-lg,
  line-soft, the accent and 2 epx when chosen; nothing changes under the pointer) with their
  names below in 11 epx, wrapping within the ring's width (`JfChoiceTileStyle`), and Fluid's Pro
  badge on its ring's corner; the theme pictures are macOS's little windows, System's split along
  its diagonal (`Controls/ThemePreview`, `Drawing/HalfPlane`). The accent swatches are 26 epx
  dots in 44 epx targets, the chosen one ringed in ink-90 1 epx outside it; the Pro badges are
  macOS's (`JfProBadgeStyle`, 10 epx bold on an accent-soft capsule); a row's name is 15 epx
  semibold over 13 epx help. Customize… is a card whose highlight fills it in its corners
  (`JfCardButtonStyle`).
* **Song rows' number and length** in type-roles.list-secondary (12 epx, regular) and ink-50,
  with tabular figures (`JfRowTimeText`), as macOS's rows.
* **Tooltips** name the control without its keyboard shortcut, in the four languages (a portable
  test reads the XAML and the string tables); the shortcuts are in docs/ui.md's Keys and the
  menus.
* **"Artist · Album":** the separator between the two links ends with a word joiner
  (`Bind.NameSeparator`): a text block's measure leaves out trailing spaces, which drew
  "Vexento ·Wait For Me".
* **The title bar:** the field reaches under it, and Now Playing's backdrop too (its stage starts
  below it, `NowPlayingView.TopInset`); v0.1.1 left the row to the window material, a black strip
  in dark mode.
* **Home** reads its sections at once (each a query on the thread pool), a section that fails
  stays empty and says why while the others show, a song chosen in a section plays the section
  from it, Favourites shows when a customized look lists it, and the welcome is a card, as on
  macOS.
* **Rows and Open Files…:** list rows take the theme's fill under the pointer in r-md corners,
  without the system's selection pill (lightweight styling in `ThemeBrushes`); Open Files… turns
  ink-90 under the pointer and presses to 97 %, as macOS's panel rows.

### How quickly it starts

Every start writes `timing:` lines to `app.log`, in milliseconds since the process started
(`Shell/Timing.cs`): the core's start, the window's build, the core's first snapshot (read on the
thread pool while the window is built, and how long the window still waited for it), the window
shown and its first frame. The smoke test adds Home's first content, each page it opens (built,
loaded, its view model's content, drawn), the covers each step asked for, and with
`JF_SMOKE_TIMING=1` playing and opening Now Playing; `scripts/smoke-test.ps1` prints them after
each run and, with `-SampleMusic`, starts the app a second time on the same folders (a start with
a library).

Timed on one GitHub `windows-latest` runner in one job (CI run 51030711706), the build with the
timing alone (`b0ded8ca`) against the hotfix's, alternating, twice each, each on fresh folders, with
the smoke test's invented library (generated tones and gradient covers, `tools/screenshots/
sample-music.mjs`), never anyone's music. Runners differ about twofold (the core's own start took
36 ms in one run and 76 ms in another), so only times from one job compare; these are a CI
runner's, not a person's PC.

| Milliseconds | Before (rounds 1, 2) | After (rounds 1, 2) |
| --- | --- | --- |
| Start with the library: window built | 749, 692 | 508, 506 |
| … of it, the core's first state on the UI thread | 413, 375 | 213, 213 |
| … window shown (since the process started) | 1,049, 963 | 778, 793 |
| … first frame | 1,150, 1,070 | 938, 955 |
| … Home's first content drawn | 1,275, 1,218 | 1,046, 1,049 |
| First start (empty library): window built | 781, 659 | 548, 506 |
| … first frame | 1,832\*, 1,038 | 956, 897 |
| … Home's first content drawn | 1,904\*, 1,115 | 1,048, 977 |
| Albums opened, drawn / its covers drawn | 79 / 126, 79 / 111 | 63 / 95, 63 / 95 |
| Settings opened, drawn | 259, 274 | 222, 222 |
| Now Playing opened, drawn | 45, 56 | 45, 63 |

\* The runner's first start of the job, with a cold disk. Opening the other pages took 33 to 166 ms
before and after alike; the snapshot itself takes about 340 ms on this runner and still keeps the
window waiting about 165 ms of it, which is where a start can gain most next (which of its slices
costs most is not measured yet).

What changed for these times: the snapshot is read on the thread pool while the window is built
(`CoreHub.BeginStart`; about 200 ms of the UI thread before); the sidebar's places are built
once instead of twice, and the face and the icons are applied only when they change (each Look
slice set a new FontFamily on every text); the system media controls, the audio device and the
network notifications start after the first frame; AccessibilitySettings' high contrast event,
refused in a desktop app with an exception at every start, is no longer asked for (UISettings'
ColorValuesChanged follows high contrast); album tiles build their play and More buttons the first
time they lift; Settings decodes its backdrop pictures at their drawn size; For You looks up only
the strings it has; Home's sections are read at once.

## v0.0.6: links, remote playback and Luminous

* **Links** ([`ui.md`](ui.md), "Links and remote playback"): an item with a `link` offers **Open in
  {Service}** (the source's name): in the song menu after Go to Artist, in a menu on the sources'
  albums, artists, playlists and folders (search and browse), in More for an artist being browsed,
  in the player's More and in Now Playing › Info under About This Song. A row that cannot play here
  shows why and opens its link when chosen. Links open with `Launcher.LaunchUriAsync`, web
  addresses only (`ItemLinks`, `ShellPlatform.OpenUrl`).
* **Remote playback** (ADR-0018): while the `Remote` slice has a source, `PlayerViewModel` shows its
  track (title, artist, artwork, progress from its anchor through the same `DisplayClock`),
  **Playing on {Device}** under the title and the session's error in a quieter line (the mini and
  compact players show the device line instead of the artist). The transport sends the usual
  commands; the volume sets the device's volume (`Remote { SetVolume }`) and hides when it has none;
  the device button opens **Devices** (`Remote { Refresh }` as it opens, each device with its
  kind's icon, the playing one checked, choosing one sends `Transfer`); More holds Open in {Service}
  and **Stop Controlling** (`End`). Lyrics say "Lyrics aren't shown while {Service} plays.", Queue
  "Up Next is in {Service}."; a session that ends with an error says so once in a notice. A
  remote source's songs have no Play Next, Play Last or Add to Playlist….
* **Luminous** (the owner's direction C): the field with four larger glows at
  `field.aurora-strength` (`Drawing/AuroraField.cs`) behind every page and the navigation pane,
  which is Clear glass (in-app acrylic) under a Mica Alt title bar; grouped surfaces in the Mist
  tint without blur (`JfMistSurface`); the player bar floats above content that fades out just
  above it; Now Playing is a stage: the Artwork backdrop, 380 epx artwork on shadow-3, lyrics
  40 epx bold (line height 1.18) from a 640 epx pane, inactive lines at 92 %, a 40 ms cascade, and
  every control in one floating Veil dock (one row; two on narrow windows, without the volume);
  grid covers at radius 16 on shadow-2 lift 4 epx on pointer-over or keyboard focus; page titles
  48 epx. Shadows are `ThemeShadow`s shared per layer and cast onto the field or the stage's
  backdrop (`Controls/Elevation.cs`; outside popups they need receivers). Translucent glass casts
  none, since a rectangular `ThemeShadow` would show through it. Without transparency (or with
  Reduce Motion and Transparency) the glass and the Mist surfaces are solid Cloud and the lyrics
  do not cascade.

**Checked here, not built:** the portable tests pass (118); the app's C# compiles against the
Windows App SDK 2.6.5 reference assemblies with generated stand-ins for the XAML compiler's members,
every XAML event handler against its event, every `x:Bind` (474) as a typed assignment, and every
literal XAML attribute (1,578) as an assignment to the WinUI property it names; every resource key
the XAML uses is defined and every `x:Uid` has resources in the four languages. The XAML compiler,
acrylic, `ThemeShadow` and everything at run time first run on Windows in CI.

## v0.0.4 design pass

The controls and motion of [`design-controls.md`](design-controls.md),
"v0.0.4: the controls as built" (after Media Player and Apple Music, in
Misty's tokens). The numbers live in `Jellyfesh.Shared` and are tested
(`Drawing/SeekGeometry.cs`, `Drawing/NowPlayingMotion.cs`, `Drawing/Easing.cs`,
`Appearance/AccentChoices.cs`, the view models; `tests/.../DesignTests.cs`);
the app only draws them.

* **Seek bar and volume** (`Controls/SeekBar.cs`, `Styles/Controls.xaml`): a
  straight line with round caps instead of style D's wave, ink-90 over
  ink-30, elapsed and remaining (−1:23) times, no thumb at rest. Hover or
  keyboard focus thickens it from 4 to 6 px and shows the 14 px ringed thumb
  (ink-90, glass-edge ring, shadow-1); dragging thickens it to 8 px and the
  times follow the thumb; touch gets 6 and 12 px and no thumb. Changes run
  over dur-1 Fluid on the compositor. Its automation peer reads
  "1:23 of 3:45" (Value pattern); Left and Right seek 5 s, Page Up and Page
  Down 30 s, Home and End go to the ends. It still redraws only when the
  fill moves by a device pixel. The volume slider is the same line.
* **Mini player and player bar** (`Views/MiniPlayer.xaml`, `Views/PlayerBar.xaml`):
  under 900 px the floating Veil capsule (`player.mini-radius` corners, one
  play button) has a 2 px progress line along its bottom edge, inset by its
  corners, instead of the ring; from 900 px of content width a floating 80 px
  player bar with `r-xl` corners: artwork and two lines (they open Now
  Playing), shuffle, previous, play, next and repeat above the seek bar, and
  the quality badge (its menu: the format line and Streaming Quality's
  levels, ADR-0026 §3), Lyrics, Queue and the volume. The mini player
  (ADR-0026 §4) has a window of its own since v0.1.2 (above).
* **Now Playing:** the artwork scales to 0.88 while paused and springs back
  (dur-3 Spring); play and pause morph; the artwork grows from the mini
  player's or the bar's through a connected animation where the toolkit
  allows (else a slide and fade) and Now Playing closes on Exit. Lyrics take
  the Lyrics size and alignment settings; sung lines are ink-30, inactive
  lines 96 % from their start edge (their centre when centred), and the lines
  below the active one settle 30 ms apart (compositor keyframes over the
  scroll). Tapping a line seeks to it.
* **Library:** large titles (`text-h2`) that scroll with the content; album
  tiles lift 2 px onto shadow-2 with a 36 px glass play button in their bottom
  start corner and press to 97 %; the album page has 240 px artwork, the
  artist in accent text (it opens the artist), genre, year and count, Play
  (accent) and Shuffle (glass), track numbers that turn into a play glyph on
  hover, a three-bar level glyph on the playing row that moves only while
  playing, and a "12 songs, 48 minutes" footer.
* **Motion:** pages fade in and rise 8 px (dur-2 Fluid) and going back fades
  (dur-1), on the compositor; theme colours crossfade (dur-4). Under reduced
  motion (Windows' animation setting off, or Reduce motion and transparency)
  pages, Now Playing and theme colours only fade, over dur-1: the artwork
  keeps its size, the level glyph stands still and lyrics jump. Flyouts and
  dialogs keep WinUI's own transitions.
* **Settings → Appearance:** Theme (System, Light and Dark with previews),
  Accent Colour (Follow the Artwork, ten swatches and a Custom hue on a
  hue-gradient track with a preview), Transparency from Solid to Clear with a
  live preview and Reduce Motion and Transparency, Now Playing Backdrop
  (Artwork, Misty, with previews), Lyrics (Lyrics Size, Lyrics Alignment, Show
  Translations, Show Romanization, Show Lyrics Bar, Desktop Lyrics: the only
  place they live), App Icon and **Customize…** ("Corners, glass, type, lyrics
  style and layout.", with a Pro badge while Pro is inactive), which opens
  Settings › Extensions. Each change is one `SetSettings` and applies at once.
* **Transparency on Acrylic:** the glass brushes' `TintOpacity` comes from
  the shared glass-alpha port (`platforms/shared/csharp/.../Glass.cs`): the
  tokens' alphas at 50 %, opaque toward Solid, halved toward Clear; at 0 %,
  or with Windows' transparency effects off, the glass is solid Cloud.

**Checked here, not built:** the portable tests pass (86, including the
design tests); the app's C# compiles against the Windows App SDK 2.6.5 and
Windows SDK projection reference assemblies with stand-ins for the XAML
compiler's classes, and every XAML file passes the metadata check (0 errors,
0 warnings, 214 `x:Uid` entries). The XAML compiler, the composition and
connected animations, Acrylic's look at each transparency and everything
else at run time first run on Windows in CI.

## One app with the others (docs/ui.md)

The Windows app follows the shared specification in [`ui.md`](ui.md): its
words in Title Case (titles, buttons, menu items, switches, tabs and group
headings; descriptions and messages stay sentences), its pages, its Settings
order and the steps that ask first. Where Windows keeps its own mechanics, it
is the navigation pane, cards in Settings, ContentDialogs for questions and
plugin settings applied with **Save**.

* **Home:** the library's size ("1,204 songs · 96 albums · 41 artists"), then
  Recently Added (albums, newest first from the core's `AlbumsSorted`),
  Recently Played and Most Played (songs). With nothing in the library and no
  source signed in, "Welcome to Jellyfesh" with **Add Music Folder…** (it adds
  the folder directly) and **Add a Source** (the Sources page).
* **Library pages:** Albums is a grid and Artists a list; Songs has **Play**
  and **Shuffle**, which play every song in the page's order
  (`Collection::Songs { sort, descending }`, nothing paged in first), and a
  song chosen plays them all from it. Albums and Songs sort from a menu (Title, Artist, Year,
  Recently Added; Songs also Album) with **Descending**; each order starts in
  its own direction (newest first for Year and Recently Added). Empty pages
  say "No Albums Yet", "No Artists Yet" or "No Songs Yet" with **Add Music
  Folder…**; Playlists says "No Playlists Yet" with **New Playlist…**,
  Favourites "No Favourites Yet" (when no source has lists to show either).
  After Favourites' songs and the Jellyfesh playlists come the sources' likes
  and playlists (ADR-0024 §3, `Views/SourceSections.xaml`): one section per
  signed-in source, "Content from {Service}" when its terms ask, "Updated 5
  minutes ago" for kept lists, each list with **Show More**
  (`SourceLibraryMore`); the page asks for `RefreshSourceLibrary` when it
  opens, and again ten minutes later.
* **Album, artist and playlist pages:** Play, Shuffle and a More menu: Play
  Next, Play Last, Add to Playlist… (New Playlist… or a playlist); a playlist
  also has Rename…, Export Playlist… and Delete Playlist…, which asks first and
  then goes back.
* **Downloads** (ADR-0025, `DownloadsPage`): **Play** and **Shuffle** with "{n}
  songs · {size} used"; **In Progress**, each with "Waiting", its percentage
  (and a bar), or the failure ("Your Jellyfin server doesn't allow downloads
  for this account.") and **Try Again**, with **Cancel** on each; while the
  core pauses downloads, "Downloads resume when you're back online." or
  "Downloads resume when you're off a metered connection."; then the
  downloaded songs by album, with
  **Remove Download…** on each song and on a whole album (asks first). Empty:
  "No Downloads Yet".
* **Song menu:** Play Next, Play Last, Add to Playlist…, Add to Favourites or
  Remove from Favourites, Download (a source's song not yet downloaded, when
  its source allows downloads; ADR-0025), Go to Album, Go to Artist and Show
  in Explorer (library songs; the core's search finds the album and artist).
  A source's album or playlist has Download in its menu and on its page's
  More; a downloaded song shows the Downloaded mark. A download the core
  cannot make yet says "Downloads aren't available in this build yet."
* **Search** (ADR-0024 §4): "Search Your Music" and a sentence before
  anything is typed; then the tabs **All**, **Library** and one per source
  that found something. All: library results first (Songs, Albums, Artists,
  as rows), then **From Your Sources**, one group per source ("Content from
  {Service}" under one that asks for credit), an item the core merged saying
  "Also in …", the latest section per source; then "Results from {Service}"
  for each source whose terms keep its results apart. A source's tab: its
  Songs, Albums, Artists and Playlists, each with **Show More**
  (`SearchMore`). A source's album, artist, playlist or folder opens its page;
  "No Results" and "Try other words." when the tab shown found nothing.
* **Sources:** the intro line, **Add a Source** (the core's presets; a service
  opens "Connect to …" for the Server Address and how to sign in, then the
  sign-in dialog), **Your Sources** (every installed source with its badge
  and "Signed in as …", "Not signed in" or "Off"; choosing one that is on
  opens its catalogue) and **Sources Settings…**, which opens Settings ›
  Sources.
* **A source's pages** (`SourceBrowsePage`, after the web's): the top level or
  a folder lists what it holds in the source's order, folders, albums and
  songs mixed; an album or a playlist has the large header (artwork, kind,
  title, the artist in accent text, the song count, **Play**, **Shuffle**,
  More with Play Next, Play Last and Open in {Service}), its songs (numbered on
  an album) and the "12 songs, 48 minutes" footer; an artist plays its albums.
  Choosing an album, artist, playlist or folder opens its page (Back returns);
  a song plays with the rest of its album or playlist after it. **Load More**
  while the source has more; "This Source Did Not Answer" with its message;
  "Nothing Here"; Open in {Service} as the main action when nothing plays here;
  "Content from {Service}" for a source that asks for credit. A source
  playlist's More has **Save as Playlist…** (it asks for the name, the
  playlist's own to begin with; `SavePlaylistCopy`); one whose songs the
  service lists only in its own app lists none and says "{Service} lists this
  playlist's songs only in {Service}.", and Play and Shuffle still start it
  there (ADR-0024).
* **Now Playing:** Queue has "Up Next", **Clear Queue** (it asks first) and
  "Nothing Up Next"; Info is "About This Song" with Title, Artist, Album, Year
  (library songs), Length, Quality (the core's label for what is decoded:
  "Hi-Res Lossless", "Lossless", "High", "Standard"), Format (what is decoded,
  "FLAC · 24-bit · 96 kHz · Stereo · 3100 kbps", once the engine opened the
  track), Lyrics (timing and file, the plugin, or "Made by AI Lyrics ·
  {engine}"; "None found") and File, and **Get Info**.
* **Get Info** (the song menu, the album, artist and source pages' More menus,
  the Info pane): a dialog that opens with what the row knows and fills in
  when the core's `Details` answer comes (matched by request id): About This
  Song (Title, Artist, Album, Version, Year, Genre, Composer, Lyricist, Label,
  Length) and Audio (Quality, Format, Bitrate, Size, ReplayGain, File or
  Source), rows without a value left out; for albums and artists the notes and
  the facts in the core's order, the service's own labels for others, and
  "Content from {Service}" when it asks for credit (`DetailsRows`,
  `DetailsViewModel`, `Shell/InfoDialog.cs`).
* **Settings:** Appearance, Playback, Library, Downloads, Sources, Extensions and About;
  no separate Lyrics section. Playback: Output (Output Device), Crossfade
  (Crossfade, Length, Album Continuity), Volume Levelling (ReplayGain,
  Preamp), Equalizer (Equalizer, Preset from the core's `EqPresets()` with
  Custom once a band moves, Preamp, the bands as the core's settings have
  them, **Reset to Flat**), Streaming (Streaming Quality) and Startup (Resume
  Playback). Downloads (ADR-0025 §2): Folder (the one in use, **Change…** and
  Show in Explorer), Quality (Original, "The file exactly as your server keeps
  it.", High, Normal, Low), File Names (ADR-0034 §1: the name picker, its
  parts as chips with a menu of Move Left, Move Right and Remove, buttons that
  add a part, the core's preview and what is wrong; Edit as Text's field is
  sent when it is left or Enter is pressed, and only a name the core calls
  valid is saved), Tags (Add Missing Tags and a checkbox per tag), Lyrics and
  Cover Files (Save .lrc Files, Save Cover Image),
  Network (**Pause on Metered Connections**, as Windows reports metered
  connections, and Downloads at Once, 1 to 4) and Space Used with **Remove All
  Downloads…** (asks first). Library: Music Folders (each with
  Show in Explorer and **Remove Folder…**, which asks first; then **Add
  Folder…**), Watch Folders and Rescan Library with the scan's progress and
  Last Scan. Sources: Add a Source, Installed (**Install from File…** in its
  heading; each source's badge, status, Enabled, a sign-in button for each
  method it offers or Sign Out, its settings, "Version · Author" and
  **Uninstall…**, which asks first; "No Sources Installed" when empty) and
  Unofficial Plugins (Allow Unofficial Plugins shows its one warning the
  first time, ADR-0033). Store builds have no Install from File… and no
  Unofficial Plugins
  (`SourcesState.CanInstallPlugins`). About: the version from the build,
  Third-Party Licences (the notices file next to the app), the log folder,
  Licence Agreement and Privacy Policy (`<website>/legal/…`), and where the
  `Update` slice is supported (direct downloads) **Check for Updates**, **Check
  for Updates Automatically** and "Jellyfesh {version} Is Available" with
  **View Release**.
* **Settings › Extensions** (v0.0.7): Jellyfesh Pro (the Pro slice in words:
  "Pro features are free in this preview build.", "Jellyfesh Pro ·
  Purchased", a code's status line (ADR-0032; `ProWords` and `ProViewModel`
  in `ViewModels/ProViewModels.cs`) with **Check Again** while its last check
  failed and **Remove Code…**, which asks first, or "AI Lyrics, AI Sorting
  and Customize are part of Jellyfesh Pro."; **Buy Jellyfesh Pro – {price}**
  and **Restore Purchases** where the build's store sells Pro; **Enter
  Code…** where `codes`; Licence Agreement, Privacy Policy, Terms of Sale),
  then each extension (plugins of kind
  `Extension`) as a card: its Pro badge while Pro is inactive, Enabled, AI
  Lyrics' API key ("API Key Added", Sign In or Sign Out), its settings in the
  app's language (`LocalizedSettingsSchema` with the strings' own language
  tag) by group with **Save**, Customize's **Reset to Defaults**, AI Lyrics'
  **On-Device Models** ("Name · Size", Download, "Downloading… 35%" with a
  bar and Cancel, "Ready" with **Delete…**, which asks first) and **Sending
  Audio** (each allowed origin with **Stop Allowing**), "Version · Author"
  and Uninstall…; **Install from File…** in the heading. Settings forms read
  schema profile 1.2: sliders for numbers and integers with both bounds
  (`multipleOf` the step, 1 for integers; ADR-0020 §3), colour wells (`format: color`, a colour picker), ordered checklists
  (ticked items in order, Move Up and Move Down), `oneOf` choices with their
  titles and `x-jf-group` headings.
* **The Pro sheet** opens from any Pro action while Pro is inactive: "Jellyfesh
  Pro", what Pro brings, Buy and Restore Purchases (store builds), Enter
  Code…, Not Now, and the legal links. **Enter Code** reads "Checking…" while
  the core reads the code list, stays open until the core accepted the code
  and words its refusal (docs/ui.md, "The Pro sheet"; `CodeEntryViewModel`),
  or shows the core's own message. The Microsoft Store build's glue
  (`Platform/StorePurchases.cs`, `JF_DISTRIBUTION_MICROSOFT_STORE` only) uses
  `Windows.Services.Store.StoreContext` with the window (`InitializeWithWindow`),
  finds the durable add-on whose product ID is `org.jellyfesh.pro`
  (`GetAssociatedStoreProductsAsync`, its formatted price), buys it with
  `RequestPurchaseAsync`, and reports its licence (`AddOnLicenses`) to the core
  with `SetStoreEntitlement` at start, after a purchase or Restore, and on
  `OfflineLicensesChanged`.

**Checked here, not built (this alignment):** the portable tests pass (105);
the view models carry the behaviour above and are tested with the fake core
(`tests/.../UiSpecTests.cs`). The app's C# compiles against the Windows App SDK
2.6.5 reference assemblies with generated stand-ins for the XAML compiler's
members, every XAML event handler against its event's delegate and every
`x:Bind` (436) as a typed assignment; a script checked that every `x:Uid` has
resources in the four languages, every resource an `x:Uid`, and every resource
key a definition. The XAML compiler itself first runs on Windows in CI.

## Layout (`platforms/windows/`)

| Path | What it is |
| --- | --- |
| `Jellyfesh.sln` | The four projects below; the app in x64 and ARM64 configurations |
| `Jellyfesh.Portable.slnf` | The same without the app, for `dotnet build` and `dotnet test` on Linux and macOS |
| `src/Jellyfesh.Shared/` | `net10.0`, no WinUI types: the core client seam (`ICoreClient`) and the shell's mirror of the core (`CoreHub`), view models (CommunityToolkit.Mvvm), formatting, drawing-time scheduling (`PlaybackTicker`, progress and lyrics presenters), settings forms from JSON Schema, the QR encoder, the app icon set |
| `src/Jellyfesh.Interop/` | `net10.0`: the only project that names `Jellyfesh.Ffi` types. `FfiCoreClient` implements `ICoreClient`; `PortDrawingTime` wraps the shared `DisplayClock` and lyrics-cursor ports (`platforms/shared/csharp/`) |
| `src/Jellyfesh.App/` | WinUI 3, `net10.0-windows10.0.19041.0`: views and platform adapters only (ADR-0001) |
| `tests/Jellyfesh.Shared.Tests/` | xUnit v3 with a fake core: view models, the hub, drawing time, the FFI mapping against `tests/contract/`, formatting, the QR encoder, the string tables |
| `scripts/build.ps1` | The CI build: native libraries, bindings, tokens, publish, zips |
| `scripts/make_icons.py` | Renders the icons from `design/icons/round4/` (committed output) |
| `scripts/fallback_theme.py` | Writes the hue-250 fallback theme from the core's colour tables |
| `Generated/` (git-ignored) | `Jellyfesh.Ffi/`, `native/jf_ffi.dll`, `Tokens.cs`, written by `cargo xtask` |

Inside the app: `App.xaml.cs` and `Program.cs` (single instance, start-up),
`MainWindow` (title bar, navigation, the Misty field, the mini player capsule
or the player bar, Now Playing, notices, keys, what opens by itself),
`Views/` (pages, the player bar, Now Playing, lyrics, queue, settings,
sign-in), `Controls/` (seek bar, lyric line, play/pause and level glyphs,
album tile, track number cell, theme previews, composition motion helpers,
QR code),
`Theming/` (theme brushes from the core's Theme slice, the look's measures,
`{th:Token}` and the glass fallbacks), `Platform/` (the window's frame, System Media
Transport Controls, taskbar buttons, window and shortcut icons, pickers, device notifications),
`Styles/Controls.xaml` (control style D, the only place control shapes live),
`Styles/Templates.xaml` (row and tile templates), `Strings/<lang>/Resources.resw`.

## Build and run

**Everything but the app (any OS):**

```bash
dotnet test --solution platforms/windows/Jellyfesh.Portable.slnf
```

Before `cargo xtask bindings --lang csharp` has run, `Jellyfesh.Interop`
compiles the binding from `core/jf-ffi/csharp/` directly, so this needs no
Rust build.

**The app (Windows 10 1809+ with the .NET 10 SDK, Rust with the MSVC
build tools, and CMake for libopus):**

```powershell
pwsh platforms/windows/scripts/build.ps1                  # both architectures, Release
pwsh platforms/windows/scripts/build.ps1 -Architectures x64 -Configuration Debug
pwsh platforms/windows/scripts/build.ps1 -SkipNative       # app only, Generated/ as it is
pwsh platforms/windows/scripts/build.ps1 -Msix             # also an unsigned MSIX (for later)
```

The script runs `cargo xtask bindings --lang csharp --release` and
`cargo xtask tokens --target csharp`, cross-builds `jf-ffi` for the other
architecture (`x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`), publishes
`Jellyfesh.App` unpackaged and self-contained for `win-x64` and `win-arm64`
(the Windows App SDK runtime and .NET are in the folder, so nothing needs
installing, ADR-0016) in the folders of "The app's folder" below, and writes
`platforms/windows/artifacts/jellyfesh-<version>-windows-<arch>.zip` with a
`.sha256`. The version comes from the `v*` tag in `GITHUB_REF_NAME`, else from
`Directory.Build.props`. `CARGO_TARGET_DIR` is respected. The app is published
ReadyToRun (precompiled, for start-up time) except where that buys little:
the Windows SDK projection (24.9 MB of IL, 55.3 MB precompiled; the app calls
a few of its methods), and the package deployment projection, which is never
loaded (`PublishReadyToRunExclude` in `Jellyfesh.App.csproj`). Trimming stays
off.

**The installer** that releases carry, `Jellyfesh-<version>-Windows-Setup.exe`, is
made from the two published folders (`platforms/windows/publish/win-<arch>/Jellyfesh`)
by `scripts/installer.ps1` with Inno Setup 6.3 or later (`installer/Jellyfesh.iss`;
the `windows-2025` runner image has Inno Setup 6.7). What is the same for both
processors is in it once (`publish/setup`, made of hard links):

```powershell
pwsh platforms/windows/scripts/build.ps1                  # both architectures first
pwsh platforms/windows/scripts/installer.ps1              # artifacts/Jellyfesh-<version>-Windows-Setup.exe
```

One Setup serves x64 and Arm64 PCs and installs the build for the PC's own
processor, with a Start menu shortcut and an uninstaller in Settings › Apps.
From v0.1.1 (ADR-0042) the person chooses where:

* **For whom.** Setup's first dialog (`PrivilegesRequiredOverridesAllowed=dialog`)
  asks whether to install for the current user only, the default, without
  administrator rights (`%LOCALAPPDATA%\Programs\Jellyfesh`), or for all users
  (`C:\Program Files\Jellyfesh`, with an administrator's permission and the
  Start menu of all users). `/CURRENTUSER` and `/ALLUSERS` answer it on the
  command line. An update keeps the way the earlier version was installed.
* **The guide**, before the folder: `installer/guide/<language>.txt`
  (`tools/release/install_guide.py` writes them), in Setup's language: what
  Jellyfesh is, where it installs, how to uninstall, what is free, what
  Jellyfesh Pro adds and how a code unlocks it, privacy in short, and links to
  the Licence Agreement, Privacy Policy and Terms of Sale on the website. There
  is no licence page: the legal texts are drafts (ADR-0042 §5).
* **The folder** on Select Destination Location, at every install
  (`DisableDirPage=no`): an update suggests the folder Jellyfesh is in
  (`UsePreviousAppDir`), and choosing another moves Jellyfesh there. A
  Jellyfesh still running from the earlier folder is closed first, after
  asking (`RegisterExtraCloseApplicationsResource`), and once the new folder
  holds Jellyfesh the earlier one is removed (`CurStepChanged` at
  `ssPostInstall`; never when one folder is inside the other); the Start menu
  shortcut and Installed apps lead to the new folder. `/DIR="folder"` names
  it in a silent install, an update too, as CI checks.
  As an update empties Jellyfesh's folder first, Setup accepts only a new,
  empty or earlier Jellyfesh folder (one with `Jellyfesh.exe`): another folder
  that holds files is refused on the page (a silent install, which passes the
  page too, then ends with exit code 1, as CI sees) and again before anything
  is copied (`PrepareToInstall`: exit code 7 when silent), and the folder is
  emptied only when it holds `Jellyfesh.exe`.
* **Ready to Install** shows the folder, for whom, and that the settings and
  library stay in `%APPDATA%\Jellyfesh` and `%LOCALAPPDATA%\Jellyfesh`, also
  after an uninstall, its long lines wrapped rather than scrolled sideways.

Setup's languages are English and Japanese, and Simplified and Traditional
Chinese when the compiler has their official translations (Inno Setup 7.0 and
later; the `windows-2025` runner's Inno Setup 6.7 has not, so its Setup leaves
them out); the guide is translated into all four. With `-SigningCertificate`,
Setup and its uninstaller are signed; `build.ps1 -SigningCertificate` signs
Jellyfesh's own files inside first. `scripts/test-setup.ps1`, which CI runs on
the Setup it compiled, installs it silently into a chosen folder, moves it with
an update, uninstalls it, has it refuse a folder with other files, updates
v0.1.2 (whose files were all in one folder) while that runs with Jellyfesh
pinned to the taskbar, and installs it for all users.

To run from Visual Studio 2022 (17.14+ with the WinUI workload) or
`dotnet build`, generate first, then pick x64 or ARM64:

```powershell
cargo xtask bindings --lang csharp
cargo xtask tokens --target csharp
dotnet build platforms/windows/src/Jellyfesh.App -p:Platform=x64
```

**Official plugins.** The Subsonic and Jellyfin plugins ship inside every
app (releases no longer carry them separately; the commercial edition of the
release workflow leaves out the unofficial community plugins). The project copies `dist/plugins/*.jfpkg`
(made by `plugins/release.sh`, or the release workflow's `plugins` artifact)
into the `Plugins` folder beside `Jellyfesh.exe`; `-p:JfBundledPluginsDir=<folder>` points
elsewhere. Without them the script warns and the app starts with no sources.
At start the app passes their paths to the core (`CoreConfig.BundledPlugins`),
which installs them on first start and updates them with the app. Until the
binding has that field, the build leaves it out (`Jellyfesh.Interop.csproj`
reads the binding's `Types.cs` to decide).

**CI.** A job on `windows-2025` runs `scripts/build.ps1` after the `plugins`
job and runs `dotnet test
platforms/windows/Jellyfesh.Portable.slnf`; another, "Windows app starts",
builds for x64 and runs the smoke test below. The library and session live in
`%APPDATA%\Jellyfesh`, artwork and backdrops in `%LOCALAPPDATA%\Jellyfesh\cache`
(the core's defaults; `JF_DATA_DIR` and `JF_CACHE_DIR` override them); the
app's own log is `%LOCALAPPDATA%\Jellyfesh\logs\app.log` (`JF_LOG_DIR` moves it).
`build.ps1` stops when a published folder is not as "The app's folder" says, or
lacks a file the app cannot start without (`Jellyfesh.exe`, and in `App`
`Jellyfesh.dll`, `jf_ffi.dll`, .NET's host, the Windows App SDK runtime, WinUI
and the app's resource index). An unpackaged build names that index after the
executable, `Jellyfesh.pri` (its compiled XAML and strings, with WinUI's merged
in); MRT Core looks for `resources.pri`, then `<executable>.pri`, in the folder
`Program.LoadWindowsAppRuntime` names (`App`), so either serves.

## The app's folder

Until v0.1.2 Jellyfesh's folder held some 440 files and folders side by side. From
v0.2.0 whoever opens it sees at once what is what:

```text
Jellyfesh\
  Jellyfesh.exe   starts Jellyfesh
  App\            everything the app needs: its own files, .NET and the Windows App SDK
  Licences\       Third-Party Notices.txt (Settings › About opens it) and the licences of
                  .NET, the Windows App SDK and the MVVM Toolkit
  Plugins\        the plugins that come with Jellyfesh
  Uninstall\      Setup's uninstaller (not in the portable zip)
```

`src/Jellyfesh.App/Folders.targets` arranges the published files, for the zip and for
Setup; `Jellyfesh.Services.AppFolders` is where the app looks for what lies beside
`Jellyfesh.exe`, and `AppContext.BaseDirectory` is `App`. A build that is not
published, and the Microsoft Store package, have everything in one folder, as the
SDKs make it.

**`Jellyfesh.exe` is the app's own process**, the .NET host, and not a small program
that starts another one. Windows knows an app without a package by the path of its
executable: the taskbar and what is pinned there, shortcuts, the firewall, and the
Windows App SDK's single-instance key. The path has not changed, so nothing shows
twice and everything pinned to v0.1.2 starts the new version. Two things lead
into `App`:

* **.NET.** The host has the path of the app's assembly written into it, relative to
  the executable (`CreateAppHost`, the SDK's own task): `App/Jellyfesh.dll`. It takes
  the runtime from that assembly's folder.
* **Windows.** The executable's manifest depends on a private side-by-side assembly
  named `App`. Windows looks for one in a folder of its name beside the executable and
  finds `App\App.manifest`, which lists each library of the Windows App SDK with its
  classes, as the SDK's build would otherwise write into the executable's manifest.
  Whoever loads one of these libraries by name then gets it from `App`. Before
  Windows 11 24H2 the Windows App SDK does not use Windows' own support for classes
  without registration; it reads the same manifest itself (UndockedRegFreeWinRT), with
  a reader that needs an end tag for every library, also one without classes
  (`build.ps1` checks). CI starts the app on both. The SDK's own way for an executable
  that lies elsewhere (`PublishSingleFile`: the library's folder in an environment
  variable that the manifest names) is not used: there the older Windows versions
  could not start the app from a folder with an ampersand in its name.

**What is left out**, because Jellyfesh never loads it:

* the Windows App SDK's components the project does not name (machine learning, AI,
  search, widgets, DirectWrite's separate copy), and of those it names the web view,
  the start with an installed runtime, background tasks and push notifications for
  packages, and Visual Studio's designer;
* WinUI's own words (`Microsoft.ui.xaml.dll.mui`) but in English, Japanese, Simplified
  and Traditional Chinese;
* .NET's parts for debuggers, its garbage collectors that a setting chooses, and
  HTTP/3 (the core has the network);
* the `.winmd` files, which describe the libraries to compilers, and the packages'
  resource indexes, which the build merges into the app's own.

The list is `JfLeftOut` in `Folders.targets`. A file .NET's host checks at start
(`Jellyfesh.deps.json`) may not simply be deleted: the host stops for a missing one,
so the targets take it out before that list is made. The smoke test's first run says
which of the libraries in `App` it never loaded; what the app starts to use later
(a component, a language) has to come back off the list.

v0.1.2 against the same app in its new folders. The Setups are the released one and the
release workflow's (run 53082917927), both with the plugins; the apps are CI's builds,
without them (runs 52674106756 and 52991716607):

| | v0.1.2 | In folders |
| --- | --- | --- |
| Files and folders side by side, as Setup installs it | 445 | 5 |
| The app for x64 | 305 MiB in 604 files | 223 MiB in 335 files |
| The app for Arm64 | 317 MiB in 600 files | 232 MiB in 335 files |
| Setup, which has both | 158 MiB | 108 MiB |
| A start: the first frame | 953 ms | 952 ms |
| … Home's first content | 1,047 ms | 1,045 ms |

The times are medians of twenty starts each, in turn, on one GitHub `windows-latest`
runner, each on fresh folders; within either, single starts differ by 50 ms and more.

**Shortcuts.** The app gives the Start menu's, the desktop's and the taskbar's
shortcuts that start it the chosen icon, a file under `App\Assets\Icons`. In dark
mode that is Steel for everyone, so a shortcut pinned to v0.1.2 names a file that is
no longer where it was: at its first start the new version gives it its icon back.

## When Jellyfesh does not start

**The log.** Every start writes `%LOCALAPPDATA%\Jellyfesh\logs\app.log` (or the
temporary folder's `Jellyfesh\logs` when that cannot be written): the version,
edition and distribution, the app's path, Windows version, architecture and
language, the data and cache folders, then each stage of start-up (loading the
Windows App SDK runtime, the single-instance check, XAML, creating the
application, WinUI loading App.xaml, the colours and styles, the core, the main
window). The colours and styles go into `Application.Resources` in
`OnLaunched`: WinUI makes the `App` object in `Application.Start`'s callback,
before it creates the thread's application resources and loads App.xaml, so
`Resources` fails there with E_UNEXPECTED (0x8000FFFF). Until the window is open it also records every
first-chance exception, so the first error of a failed start is there even when
something later catches it. Lines carry the time and the process id. **Open Log
Folder** is in Settings › About; a person reporting a problem sends `app.log`.

**The core's log** (v0.1.1). The core and its plugins log through `tracing`,
which the app does not keep by default. With the environment variable `JF_LOG`
set to a filter when Jellyfesh starts (`info`, or `info,jf_plugin=debug` for
the plugins' own lines, such as a sign-in's statuses), the core writes
`core.log` beside `app.log` (`JF_LOG_DIR` moves both; `core/jf-ffi/src/log_file.rs`).
A log over 5 MB starts again. Nothing is written without `JF_LOG`; plugins
never log secrets. For the installer's build, quit Jellyfesh, then in
PowerShell `$env:JF_LOG = "info,jf_plugin=debug"` and start `Jellyfesh.exe`
from the same window; for the Microsoft Store build, `setx JF_LOG
"info,jf_plugin=debug"`, sign out of Windows and in again, and start
Jellyfesh (`setx JF_LOG ""` turns it off).

**A failed start is shown, never silent.** A failure before the main window is
open is logged in full and shown: a small window ("Jellyfesh Could Not Start",
the stage and the error, the log file's path and **Open Log Folder**), or a
message box with the same when XAML itself could not start. Jellyfesh then
exits. It never stays running without a window, which would also swallow every
later start through the single-instance redirect. Other safety nets:

* The Windows App SDK's self-contained start (what its UndockedRegFreeWinRT
  auto-initializer does in a module initializer) runs at the top of `Main`
  instead (`WindowsAppSdkUndockedRegFreeWinRTInitialize` is off), so a runtime
  that cannot load is reported rather than ending the process before any of
  Jellyfesh's code runs.
* Optional Windows parts (the title bar, the window and taskbar icons,
  the taskbar buttons, the system media controls, audio device notifications,
  the caption buttons' colours) are each guarded: one that fails on a PC is
  logged once and the window opens without it.
* A second start waits at most 20 s for the running Jellyfesh to take it, then
  says that Jellyfesh is running but not answering. Closing the window releases
  the single-instance key first (as the Windows App SDK recommends), so a new
  start opens a new window instead of handing itself to a process that is
  shutting down; and a shutdown that takes longer than 2 minutes (the core waits
  up to one for plugin installs under way) ends the process.
* Exceptions on other threads and unobserved task exceptions are logged.
  Native crashes (outside .NET) appear in Windows' Event Viewer, Windows Logs ›
  Application, as Application Error and .NET Runtime entries.

**`Jellyfesh.exe --smoke-test`** starts the core and the main window, waits for
its first frames, opens every section (Home, Albums, Artists, Songs, Playlists,
Favourites, Downloads, Search, Sources, Settings), each loaded and drawn, opens
and closes the welcome guide, the plugin guide's pages, the opening animation and
the mini player, closes the
window (which shuts the core down) and exits. It registers its own
single-instance key, so a running Jellyfesh never takes it, and shows nothing:

| Exit code | Meaning |
| --- | --- |
| 0 | Every page opened |
| 1 | Start-up failed, or anything failed on the way (the log says where) |
| 2 | It timed out (3 minutes to open every page) |
| 3 | Another Jellyfesh took the start, or did not answer |
| 4 | Shutting down did not end in 2 minutes |

`scripts/smoke-test.ps1` runs it twice: from the publish folder (its own data,
cache and log folders, or with `-DefaultFolders` the user's, as in CI), and from
a copy in a folder whose path has spaces, an ampersand and non-ASCII characters,
with its folders on such paths too, as for a Windows user name that is not ASCII.
It prints the log after each run and the event log's entries about Jellyfesh after
a failed one, and keeps the logs in `<WorkDir>\logs`; `-InPlaceOnly` runs only
the first (the release workflow uses it for the app Setup installed). CI also runs
it on Windows Server 2022, an older Windows ("The app's folder" says why).

With `-Screenshots` the first run also pictures every step and uses the app as a person does, with
the desktop's own mouse and keyboard (`Shell/SmokeDesktop`, through `SendInput`: a cursor that
`SetCursorPos` puts somewhere reaches no window): it opens a place from the top bar and moves the
window by it, clicks a lyric, moves, locks and closes Desktop Lyrics, plays and pauses in the mini
player, moves it, drags its edge and its corner, chooses from its menu, hides it at the screen's
edge and opens Jellyfesh from its cover, and records a shortcut key. A step of Desktop Lyrics or
the mini player that fails lets the others go on; the run fails at its end and names them all. The
pictures are read from the screen, since RenderTargetBitmap has none of what only the compositor
draws. `-SampleMusic` gives it songs, `-Customize` a package of the Customize plugin for the
shortcut keys: CI packs it from this repository without the release key, so the app takes it as an
unofficial plugin (only in a run started by hand: it takes minutes). The second run is then in
Japanese (`JF_SMOKE_LANGUAGE`), on CI with Windows' text at 130 %, and its pictures (`ja-…`) are
the ones to look at for words that do not fit. A last start is a person's first one, without
`--smoke-test`: the opening animation and the guides that open by themselves (`start-…`); it has
to stay, to take a second start (which hands itself over and ends), and to end when its window is
closed. This build has no plugins of its own, so the rows that Settings › Sources and the plugin
guide have for a release's are pictured with stand-ins (`Shell/SmokeDialogs`). Beside the shapes a
run fails for a picture that does not load, a dialog that is not in the window, and a switch in
another colour than the theme's.

```powershell
pwsh platforms/windows/scripts/build.ps1 -Architectures x64
pwsh platforms/windows/scripts/smoke-test.ps1
```

## How it works

* **One seam.** Only `Jellyfesh.Interop` names binding types; everything else
  uses the model in `Jellyfesh.Shared/Core/`, so a renamed binding member is
  fixed in `FfiMapping.cs` alone. Queries run off the UI thread; a feature the
  core answers with `NotAvailable` shows "coming in a later build", not an
  error.
* **Events.** `CoreHub` keeps the newest copy of each slice from the core's
  event thread and applies them on the UI thread once per dispatcher turn, so a
  scan reporting thousands of files costs one update per frame at most.
* **Drawing time.** Anchors feed the ported `DisplayClock`; `PlaybackTicker`
  redraws only at the next visible change (the next second, the next pixel of
  the seek bar or a progress line, the next lyric line or word) and sleeps
  between. While paused, minimised or with Now Playing closed nothing is
  scheduled (Still mode). The word being sung is swept by a compositor
  animation over its remaining time, so no app code runs per frame even then.
  The window's monotonic clock is `Stopwatch` with an offset measured once
  against `MonotonicNowNs()` (both count QueryPerformanceCounter ticks).
* **Pictures** are loaded by file URIs from `FileUris`, never from `Uri.AbsoluteUri`: WinUI reads each escaped
  byte as a character of its own, so a cover in a folder with a Chinese name or an é (the person's Windows
  name, for one) would not be found.
* **Lists.** Albums and playlists are `GridView`s with fixed tile sizes,
  artists, songs and favourites `ListView`s; every row is a placeholder until its
  page of the core's query arrives, and thumbnails are requested at the drawn
  size, two at a time, off the UI thread, and cancelled when a row scrolls away.
  "Long lists" above has what else keeps them quick.
* **The lyrics bar** (Show Lyrics Bar, on by default): in the player bar the
  line being sung takes the artist's place under the title, with its
  translation when Show Translations is on. `LyricsBarPresenter` follows the
  core's `lyrics_bar` rule through the ported `LyricsBars.At` (the line being
  sung, and in a pause the one sung last, which dims in a long one; the next
  line for Desktop Lyrics): a word-timed line fills word by word in the accent
  (the artwork's highlight), drawn as in Now Playing (`SungText`), told again
  only when the word, the line or the anchor changes. Too long for its row, it
  fades out at the end; a line that is lit as a whole ends with "…".
* **Desktop Lyrics** (Settings › Appearance › Lyrics, or the player's More
  menu): a window of its own on acrylic at the bottom of the screen, always on
  top and out of Alt+Tab (`OverlappedPresenter.CreateForToolWindow`,
  `IsAlwaysOnTop`, `SetBorderAndTitleBar(false, false)`,
  `AppWindow.IsShownInSwitchers`), with the current line (30 px) and the next
  (dimmed). It is dragged by its glass; its tools (shown under the pointer)
  are Lock, which lets clicks pass through it (a layered window with
  `WS_EX_TRANSPARENT`, fully opaque through `SetLayeredWindowAttributes`), and
  Close, which turns the setting off. More offers **Unlock Desktop Lyrics**
  while it is locked.
* **Discover** (`DiscoverViewModel`, `SourceDiscoverPage`): choosing a source on
  the Sources page opens its Discover page: the source's name and status with
  **Browse** (its own folders) in the header, then the shelves of the core's
  `Discover` answer (matched by request id): row shelves scroll sideways as
  covers, grid shelves wrap, chart shelves are numbered lists, each with **See
  All** when it has more (browsing its node). Shelves the core makes are worded
  by their id (For You, Recently Added, Most Played, Rediscover). While
  loading, placeholders the shape of the shelves; on failure, the core's words
  and **Try Again**. An album, artist or playlist opens its page; a song plays
  with its shelf's songs.
* **Artist and album pages for source songs:** a source's song with the
  source's artist and album ids (`SourceItem.artist_id`, `album_id`) offers Go
  to Artist and Go to Album in its menu; they open the source page of that
  artist or album (`Browse` of the id), which asks for its `Details` when the
  source offers them: the picture for the header and the notes or biography
  (three lines, **More** shows it whole), and Get Info in More.
* **The look** (ADR-0020, the `Look` slice, applied live by `LookRules`): the
  navigation pane shows the slice's places in its order, Downloads (which the
  look does not place) after the last of the library's (a separator before
  Search and Sources; Settings always); Home shows the sections it lists, in
  its order; text uses the platform's face for the typeface (Segoe UI
  Variable, Georgia for serif, Cascadia Mono for mono; Windows has no rounded
  face, so Rounded keeps the system's); the aurora field fades with a weaker
  aurora (never brighter than the default); glass is drawn at the
  Transparency setting times the look's glass, so a look without glass is
  solid Cloud and Reduce Transparency still wins (WinUI's acrylic has no blur
  amount to scale). Lyrics: the lines take the look's weight (Regular 400 to
  Heavy 800; Bold by default); the current line and its sung words light up in
  the highlight (ink-90 for Artwork, as before; the accent text colour; or the
  plugin's colour), and the lyrics bar and Desktop Lyrics, which light words in
  the accent, take a colour of the look's own. Now Playing on
  windows of 760 epx and more: Stage is the v0.0.6 layout; Artwork shows a
  large cover (520 epx, 440 on medium windows) with the line being sung under
  it in place of the Lyrics pane (Queue, Info and Comments keep the stage);
  Lyrics lays the chosen pane across the window under a row with a 72 epx
  cover and the titles; narrower windows keep one view at a time. The
  mini-player: Bar is the player bar from 900 epx and the capsule below it
  (v0.0.6); Compact is the capsule (cover, title, play) stretched into a bar
  as wide as the player bar; Floating is the capsule at every width. Corners,
  text size and density: "Customize's Corners, Text Size and Density" above.
* **Comments** (`CommentsViewModel`): for songs from sources whose
  `PluginSummary.comments` is true, Now Playing has a fourth pane: "Comments
  from {Service}", "Popular" (the first page's hot comments) then "Latest",
  each with the author's picture (through the core), name, age ("3 days ago")
  and likes, and the text; more load near the end of the list; "No Comments
  Yet" without any. Read-only, asked by request id when the pane opens.
* **AI Lyrics** (`AiLyricsViewModel`, from the `AiLyrics` slice): the Lyrics
  pane offers **Create Synced Lyrics** under "No Lyrics" and **Time These
  Lyrics** under plain lyrics while AI Lyrics is offered (or Pro is inactive,
  when it opens the Pro sheet); the song's job shows its stage ("Reading
  Audio…", "Sending to {host}…", "Recognising… 42%", "Timing Words…") with a
  bar and **Cancel**; what is needed first shows in words: a model to
  download (**Download**, then "Downloading {Model}… 35%" with **Cancel**), an
  API key (**Open AI Lyrics Settings**, Settings › Extensions), or why it
  cannot work; a failed job says "Couldn't make lyrics: {message}" with **Try
  Again**. The first upload to an origin asks "Send This Song to {origin}?"
  (**Allow** sends `AllowAudioUpload`, then `MakeLyrics`). Lyrics AI Lyrics
  made say "Made by AI Lyrics · {engine}" under the last line, and More adds
  **Make Again** and **Delete Made Lyrics** (asks first). The song menu offers
  **Create Synced Lyrics** after Go to Artist for library songs.
* **Covers from sources** ([`core-api.md`](core-api.md), "Covers"): the app
  never fetches a picture itself. Rows, page headers, Now Playing (at 1024 px)
  and the system media controls ask `SourceArtwork(url, size)` through
  `ThumbnailService.GetSourceAsync`: a cached file loads at once; otherwise the
  placeholder stays until the core's `Artwork` event brings the file (at most a
  minute). A picture the core cannot have is not asked for again for ten
  minutes. Items a source lists without a picture carry a
  `jellyfesh-artwork://` reference, which goes the same way (the core asks the
  plugin); no URL is ever loaded by the app itself.
* **Look.** Colours come from the core's Theme slice into shared brushes
  (Misty PLT-03), crossfaded over 600 ms on a new hue; sizes from the
  generated tokens through the look's resources and `{th:Token}`. The field covers
  the window; glass (in-app acrylic tinted Clear, Mist or Veil, its tint
  opacity set by the Transparency setting) turns into solid Cloud when
  transparency is off, in Battery Saver, high contrast, with Reduce motion and
  transparency or at a Transparency of 0 %. Now Playing has both styles: the
  core's baked backdrop (Artwork) or the Misty field with the artwork on a
  Clear frame (Misty).
* **Windows parts.** System Media Transport Controls through
  `SystemMediaTransportControlsInterop.GetForWindow`; three taskbar thumbnail
  buttons (`ITaskbarList3`, clicks through a subclassed window procedure); the
  window and taskbar icon by `WM_SETICON`, and the Start menu and desktop
  shortcuts that point at this executable get the chosen icon (ADR-0017;
  icons other than Ice and Steel are packed into an `.ico` from their PNGs on
  first use, in `%LOCALAPPDATA%\Jellyfesh\Icons`); `RefreshDevices` on audio
  device notifications (ADR-0009); `SetNetworkState` at start and on each
  network change (`NetworkInformation`: online is internet access, metered is
  a fixed or variable cost, roaming or a data limit near or over;
  ADR-0026 §1); one instance per user.
* **Strings.** English, Simplified Chinese, Traditional Chinese and Japanese
  in `.resw` (x:Uid for XAML text, `ILocalizer` keys for messages); a test
  keeps the four tables and the code's keys in step.

## Keys

The app has no table of keys: the core has them, with the ones recorded in Customize
(ADR-0052; [`shortcut-keys.md`](shortcut-keys.md)). Settings › About › Keyboard Shortcuts
and the menus show what the look lists.

A press goes to the core as it wants it (`Platform/Keys`, `ViewModels/KeyPresses`: the key without
what the keyboard's layout makes of it with Shift or AltGr), once: keys with Ctrl or Alt, the F keys
and the arrows with Shift before the focused control sees them (`PreviewKeyDown`), so a list or a slider
does not take them, and the rest after it (`KeyDown`), so a focused button or list keeps its own Space.
`ViewModels/ShortcutActions` carries the command out. While a text field has the focus only the
keys that work there too count, which the core knows. The mini player's window gives its keys to
the same place.

**The focus goes with the page.** When a page opens, or comes back with no card to go back to, it takes the
focus that the page before it had (`JfPage.TakeFocus`), without a ring: Space goes on playing and pausing, Tab
goes to the page's first control, and a screen reader says its title. Windows would give the focus to the
window's first button, Back, for Space to press.

These stay the app's own:

| Key | Action |
| --- | --- |
| The keyboard's and the mouse's Back | Back |
| Alt+Up / Alt+Down, Delete | Move or remove the selected queue or playlist row |
| Left / Right on the seek bar | Seek 5 s (Page Up / Page Down: 30 s; Home / End: start / end) |
| Up / Down in the lyrics, Enter | From line to line; play from the line |

Media keys reach the app through the media transport controls.

## Verified here, and not

The `net10.0` projects build with warnings as errors and their tests pass on
Linux. WinUI cannot build on Linux, so the app's C# was compiled against the
Windows App SDK 2.6.5 and Windows SDK projection reference assemblies with
stand-ins for the XAML compiler's partial classes, and every XAML file was
checked against the WinUI metadata and the compiled view models (element
types, properties, attached properties, events and their handlers, enum
values, resource keys, `x:Bind` paths and two-way types, content models).
The XAML compiler itself, MRT Core resource loading, and everything at run
time (the window's frame, SMTC, taskbar buttons, icons, NativeAOT spike S8) first run on
Windows in CI.

Every project targets .NET 10 (LTS, ADR-0007); .NET 8 reached end of support
on 2026-11-10.
