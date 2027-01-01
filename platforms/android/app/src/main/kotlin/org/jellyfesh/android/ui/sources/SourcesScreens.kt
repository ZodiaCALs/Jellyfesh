package org.jellyfesh.android.ui.sources

import org.jellyfesh.android.ui.theme.ButtonKind
import org.jellyfesh.android.ui.theme.IconKind
import org.jellyfesh.logic.core.ItemRef
import org.jellyfesh.android.ui.player.rememberDetails
import org.jellyfesh.android.ui.player.KnownInfo
import org.jellyfesh.android.ui.player.Blurb
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import org.jellyfesh.logic.sources.SettingsSchema
import org.jellyfesh.android.ui.components.WrapRow
import org.jellyfesh.android.ui.components.PullToRefresh
import org.jellyfesh.android.ui.components.rememberPageRefresh
import org.jellyfesh.logic.core.RefreshPage
import org.jellyfesh.android.ui.components.SheetAction
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch
import org.jellyfesh.android.R
import org.jellyfesh.android.images.ArtKey
import org.jellyfesh.android.images.rememberArtwork
import org.jellyfesh.android.ui.components.BackBar
import org.jellyfesh.android.ui.components.EmptyState
import org.jellyfesh.android.ui.components.InitialTile
import org.jellyfesh.android.ui.components.JfText
import org.jellyfesh.android.ui.components.LoadingRow
import org.jellyfesh.android.ui.components.LocalOverlays
import org.jellyfesh.android.ui.components.NavRow
import org.jellyfesh.android.ui.components.Notice
import org.jellyfesh.android.ui.components.Overlays
import org.jellyfesh.android.ui.components.ScreenTitle
import org.jellyfesh.android.ui.components.SectionHeader
import org.jellyfesh.android.ui.data.LocalGraph
import org.jellyfesh.android.ui.library.AlbumHeader
import org.jellyfesh.android.ui.library.PlayButtons
import org.jellyfesh.android.ui.library.SongsFooter
import org.jellyfesh.android.ui.library.barFade
import org.jellyfesh.android.ui.library.listPadding
import org.jellyfesh.android.ui.nav.LocalNav
import org.jellyfesh.android.ui.actions.rememberTrackActions
import org.jellyfesh.android.ui.search.SourceItemRow
import org.jellyfesh.android.ui.search.runItemAction
import org.jellyfesh.android.ui.search.sourceItemMenu
import org.jellyfesh.android.ui.signals.describeFailure
import org.jellyfesh.android.ui.theme.Badge
import org.jellyfesh.android.ui.theme.ButtonStyle
import org.jellyfesh.android.ui.theme.Jf
import org.jellyfesh.android.ui.theme.JfButton
import org.jellyfesh.android.ui.theme.JfIconButton
import org.jellyfesh.android.ui.theme.JfSwitch
import org.jellyfesh.android.ui.theme.JfTextField
import org.jellyfesh.android.ui.theme.JfType
import org.jellyfesh.android.ui.theme.statusBarFade
import org.jellyfesh.android.ui.theme.fadeUnderTop
import org.jellyfesh.logic.core.AuthMethod
import org.jellyfesh.logic.core.CollectionRef
import org.jellyfesh.logic.core.Command
import org.jellyfesh.logic.core.CoreEvent
import org.jellyfesh.logic.core.ItemKind
import org.jellyfesh.logic.library.SourceLibraryModel
import org.jellyfesh.logic.core.PluginBadge
import org.jellyfesh.logic.core.PluginSummary
import org.jellyfesh.logic.core.SourcePreset
import org.jellyfesh.logic.nav.Screen
import org.jellyfesh.logic.nav.SettingsSection
import org.jellyfesh.logic.sources.AuthFlow
import androidx.compose.runtime.collectAsState
import org.jellyfesh.android.ui.components.ActionRow
import org.jellyfesh.android.ui.components.JfIcon
import org.jellyfesh.android.ui.actions.openLinkIntent
import org.jellyfesh.android.ui.player.streamingQualityName
import org.jellyfesh.logic.core.StreamingQuality
import org.jellyfesh.logic.core.SourcesSnapshot
import org.jellyfesh.logic.core.SourceOffer
import org.jellyfesh.logic.sources.OfferLine
import org.jellyfesh.logic.sources.SourceOffers
import androidx.compose.ui.semantics.heading
import androidx.compose.foundation.selection.selectableGroup
import org.jellyfesh.android.ui.components.ChoiceRow
import org.jellyfesh.logic.sources.Accounts
import org.jellyfesh.logic.sources.BrowseModel
import org.jellyfesh.logic.sources.BrowseState
import org.jellyfesh.logic.settings.SettingsEdits
import org.jellyfesh.logic.sources.UnofficialPlugins
import org.jellyfesh.logic.sources.Links
import org.jellyfesh.logic.sources.SourceItems
import org.jellyfesh.logic.sources.SourceOpen
import org.jellyfesh.logic.sources.SourceState
import org.jellyfesh.logic.sources.YourSources
import org.jellyfesh.logic.state.CoreState
import org.jellyfesh.android.ui.library.rememberOrigin
import org.jellyfesh.android.ui.library.rememberPagePerch
import org.jellyfesh.android.ui.motion.cascades
import org.jellyfesh.android.ui.motion.part
import org.jellyfesh.android.ui.motion.perch
import org.jellyfesh.android.ui.motion.rememberCascade

/**
 * The Sources tab (docs/ui.md, "Sources"): what sources are, Add a Source (the core's services),
 * Your Sources (each installed source with its icon and status; choosing one browses it, or opens
 * its page while it is off or has nothing to browse), then Sources Settings…, which opens
 * Settings › Sources (where Install from File… is, as in every app).
 */
@Composable
fun SourcesScreen(state: CoreState) {
    val nav = LocalNav.current
    val connect = rememberConnectSheet()
    val signIn = rememberSignIn()
    // Extensions (AI Lyrics, Customize) are in Settings › Extensions, not among the sources.
    val plugins = YourSources.sources(state.sources.plugins)
    val presets = state.sources.presets
    LazyColumn(Modifier.fillMaxSize().statusBarFade(), contentPadding = listPadding()) {
        item(key = "title") {
            ScreenTitle(
                stringResource(R.string.tab_sources),
                Modifier.windowInsetsPadding(WindowInsets.statusBars),
                subtitle = stringResource(R.string.sources_subtitle),
            )
        }
        // Android 17: sources on the home network need Local Network access.
        item(key = "local-network") { LocalNetworkNotice(state.sources.plugins) }
        // The services Jellyfesh offers, each while its official plugin is installed.
        if (presets.isNotEmpty()) {
            item(key = "add-h") { SectionHeader(stringResource(R.string.sources_add)) }
            items(presets, key = { "preset:${it.id}" }) { preset ->
                PresetRow(preset, state.sources.plugins) { connect.open(preset) }
            }
        }
        item(key = "yours-h") { SectionHeader(stringResource(R.string.sources_your)) }
        if (plugins.isEmpty()) {
            item(key = "empty") { EmptyState(R.drawable.ic_sources, stringResource(R.string.sources_empty_title), stringResource(R.string.sources_empty_body)) }
        }
        items(plugins, key = { it.id }) { plugin ->
            NavRow(
                title = plugin.name,
                subtitle = pluginStatus(plugin),
                onClick = {
                    // As on Jellyfesh Web: its Discover page, else signing in, else Settings › Sources.
                    when (val open = YourSources.opens(plugin)) {
                        is SourceOpen.Page -> nav.push(open.screen)
                        SourceOpen.SignIn -> plugin.authMethods.firstOrNull()?.let { signIn.start(plugin, it) }
                        SourceOpen.Settings -> nav.openSettings(SettingsSection.Sources)
                    }
                },
                leading = { PluginIcon(plugin.name, plugin.icon) },
            )
        }
        item(key = "actions") {
            Row(Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) {
                JfButton(stringResource(R.string.sources_settings), { nav.openSettings(SettingsSection.Sources) }, icon = R.drawable.ic_settings)
            }
        }
    }
}

/**
 * A source's line in a list: its badge, then "Off", "Signed in as …" or "Not signed in"; a source
 * that needs no sign-in shows its badge alone ([YourSources.state]).
 */
@Composable
fun pluginStatus(plugin: PluginSummary): String {
    val badge = stringResource(if (plugin.badge == PluginBadge.Official) R.string.badge_official else R.string.badge_community)
    val state = when (YourSources.state(plugin)) {
        SourceState.Off -> stringResource(R.string.source_disabled)
        SourceState.SignedIn -> stringResource(R.string.source_signed_in, plugin.account.orEmpty())
        SourceState.NotSignedIn -> stringResource(R.string.source_not_signed_in)
        SourceState.Ready -> null
    }
    return listOfNotNull(badge, state).joinToString(" · ")
}

/** A service of Add a Source (the Sources tab and Settings › Sources): its picture, name and line. */
@Composable
fun PresetRow(preset: SourcePreset, plugins: List<PluginSummary>, onClick: () -> Unit) {
    NavRow(
        title = preset.name,
        subtitle = presetDescription(preset),
        onClick = onClick,
        leading = { PluginIcon(preset.name, plugins.firstOrNull { it.id == preset.plugin }?.icon) },
    )
}

/** The line under a service in Add a Source: the account once signed in, else what the service is. */
@Composable
private fun presetDescription(preset: SourcePreset): String? {
    val account = preset.account
    val about = presetAbout(preset.id)
    return when {
        account != null -> stringResource(R.string.source_signed_in, account)
        about != null -> stringResource(about)
        else -> null
    }
}

/** What a service is, by its stable id; null for one this version of the app does not know yet. */
private fun presetAbout(id: String): Int? = when (id) {
    "jellyfin" -> R.string.sources_add_jellyfin
    "navidrome" -> R.string.sources_add_navidrome
    "subsonic" -> R.string.sources_add_subsonic
    "qqmusic" -> R.string.sources_add_qqmusic
    "spotify" -> R.string.sources_add_spotify
    "netease" -> R.string.sources_add_netease
    else -> null
}

/**
 * A source's or a service's picture: its plugin's icon (a file in the core's cache), drawn as the
 * package made it, since it comes shaped already; the sources glyph while it loads or when the
 * package has none. Add a Source, Your Sources and Settings › Sources › Installed show it.
 */
@Composable
fun PluginIcon(name: String, icon: String?) {
    val size = 44.dp
    val px = with(LocalDensity.current) { size.roundToPx() }
    val image = rememberArtwork(LocalGraph.current.images, icon?.let { ArtKey.File(it) }, px)
    if (image != null) {
        Image(image, contentDescription = null, modifier = Modifier.size(size))
    } else {
        InitialTile(name, size, icon = R.drawable.ic_sources)
    }
}

/**
 * Picks a `.jfpkg` with the system's document picker and hands it to the core (copied to the
 * cache first: the core installs from a path). Returns the action that opens the picker.
 */
@Composable
fun rememberPluginInstaller(): () -> Unit {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val ok = graph.library.installPlugin(uri)
            overlays.toast(context.getString(if (ok) R.string.source_installing else R.string.source_install_failed))
        }
    }
    return remember(picker) { { picker.launch(arrayOf("application/octet-stream", "application/zip", "application/x-jfpkg")) } }
}

/**
 * Allow Unofficial Plugins' one warning (ADR-0033, docs/ui.md "Steps that ask first"): shown the
 * first time the switch turns on, while the core says it is due; I Understand, Allow runs [show]'s
 * `onAccept`.
 */
@Stable
class UnofficialWarning internal constructor(private val overlays: Overlays, private val context: android.content.Context) {
    fun show(onAccept: () -> Unit) {
        overlays.showSheet(context.getString(R.string.disclosure_allow_title)) { dismiss ->
            Column(Modifier.padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                JfText(stringResource(R.string.disclosure_lead), style = JfType.small, color = Jf.colors.ink90)
                listOf(
                    R.string.disclosure_2,
                    R.string.disclosure_3,
                    R.string.disclosure_4,
                    R.string.disclosure_downloads,
                    R.string.disclosure_files,
                ).forEach {
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        JfText("•", style = JfType.small, color = Jf.colors.ink70)
                        JfText(stringResource(it), style = JfType.small, color = Jf.colors.ink90)
                    }
                }
                Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                    JfButton(stringResource(R.string.action_cancel), dismiss)
                    JfButton(stringResource(R.string.disclosure_accept), {
                        dismiss()
                        onAccept()
                    }, style = ButtonStyle.Accent)
                }
            }
        }
    }
}

@Composable
fun rememberUnofficialWarning(): UnofficialWarning {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    return remember(overlays, context) { UnofficialWarning(overlays, context) }
}

/**
 * Allow Unofficial Plugins' switch (Settings › Sources, the plugin guide): the first time it turns on it
 * shows the one warning (ADR-0033); on, every unofficial plugin is on with no question of its own.
 */
@Composable
fun AllowUnofficialSwitch(state: CoreState) {
    val graph = LocalGraph.current
    val warning = rememberUnofficialWarning()
    JfSwitch(state.settings.allowCommunityPlugins, { on ->
        when (UnofficialPlugins.step(on, state.sources.communityWarning)) {
            UnofficialPlugins.Step.Warn -> warning.show { graph.send(Command.AllowCommunityPlugins) }
            UnofficialPlugins.Step.Allow -> graph.send(Command.AllowCommunityPlugins)
            UnofficialPlugins.Step.TurnOff -> graph.send(SettingsEdits.set(state.settings) { copy(allowCommunityPlugins = false) })
        }
    })
}

/**
 * An installed plugin: its icon, name and badge with Enabled (Settings › Sources › Installed, the plugin
 * guide). An unofficial plugin's switch works while Allow Unofficial Plugins is on and asks nothing
 * (ADR-0033); a source the core calls local asks for Local Network access (Android 17).
 */
@Composable
fun PluginHead(plugin: PluginSummary, modifier: Modifier = Modifier) {
    val graph = LocalGraph.current
    val localNetwork = LocalLocalNetwork.current
    val enabledLabel = stringResource(R.string.source_enabled)
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        PluginIcon(plugin.name, plugin.icon)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            JfText(plugin.name, style = JfType.listTitle.copy(fontSize = JfType.body.fontSize, fontWeight = FontWeight.SemiBold), maxLines = 2)
            Badge(
                stringResource(if (plugin.badge == PluginBadge.Official) R.string.badge_official else R.string.badge_community),
                warning = plugin.badge == PluginBadge.Community,
            )
        }
        JfSwitch(
            plugin.enabled,
            { on ->
                val send = {
                    graph.send(Command.SetPluginEnabled(plugin.id, on))
                    Unit
                }
                if (on && localNetwork != null) localNetwork.beforeConnecting(plugin.name, plugin.localNetwork, send) else send()
            },
            Modifier.semantics { contentDescription = enabledLabel },
            enabled = UnofficialPlugins.canSwitch(plugin, graph.store.state.value.sources),
        )
    }
}

/**
 * "Connect to …" for a service in Add a Source: its server's address (for a self-hosted server)
 * and one button per way to sign in. A button closes the sheet and starts the sign-in, whose
 * steps the sign-in sheet then shows.
 */
@Stable
class ConnectSheet internal constructor(
    private val overlays: Overlays,
    private val context: android.content.Context,
    private val signIn: SignIn,
) {
    fun open(preset: SourcePreset) {
        overlays.showSheet(context.getString(R.string.sources_connect_title, preset.name)) { dismiss ->
            ConnectContent(preset, dismiss) { address, method -> signIn.connect(preset, address, method) }
        }
    }
}

@Composable
fun rememberConnectSheet(): ConnectSheet {
    val overlays = LocalOverlays.current
    val context = LocalContext.current
    val signIn = rememberSignIn()
    return remember(overlays, context, signIn) { ConnectSheet(overlays, context, signIn) }
}

@Composable
private fun ConnectContent(preset: SourcePreset, dismiss: () -> Unit, connect: (address: String, method: AuthMethod) -> Unit) {
    // Starts from the address the plugin has now, so connecting again only needs a sign-in method.
    var address by remember { mutableStateOf(preset.address.orEmpty()) }
    val ready = AuthFlow.canConnect(preset, address)
    Column(Modifier.padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (preset.needsAddress) {
            JfTextField(
                value = address,
                onValueChange = { address = it },
                label = stringResource(R.string.sources_connect_address),
                placeholder = preset.addressExample,
                keyboard = KeyboardType.Uri,
            )
        }
        preset.authMethods.forEach { method ->
            JfButton(
                stringResource(signInLabel(method)),
                {
                    dismiss()
                    connect(address, method)
                },
                modifier = Modifier.fillMaxWidth(),
                style = if (method == AuthMethod.PasswordExchange) ButtonStyle.Accent else ButtonStyle.Plain,
                icon = signInIcon(method),
                enabled = ready,
            )
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            JfButton(stringResource(R.string.action_cancel), dismiss)
        }
    }
}

/**
 * What {Service} Gives Jellyfesh (docs/ui.md, v0.0.10): the end of a source's page, one line for
 * each thing the core says the source offers, in the core's order.
 */
@Composable
fun SourceOffersList(plugin: PluginSummary) {
    val lines = SourceOffers.lines(plugin)
    if (lines.isEmpty()) return
    val colors = Jf.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        JfText(stringResource(R.string.offers_title, plugin.name), style = JfType.section, modifier = Modifier.semantics { heading() })
        lines.forEach { line ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                JfIcon(R.drawable.ic_check, colors.ink50, size = 16.dp)
                JfText(offerText(line, plugin.name), style = JfType.small, color = colors.ink70)
            }
        }
    }
}

@Composable
private fun offerText(line: OfferLine, service: String): String = when (line.offer) {
    SourceOffer.Search -> stringResource(R.string.offer_search)
    SourceOffer.LikedSongs -> stringResource(R.string.offer_liked_songs)
    SourceOffer.LikedAlbums -> stringResource(R.string.offer_liked_albums)
    SourceOffer.LikedArtists -> stringResource(R.string.offer_liked_artists)
    SourceOffer.Playlists -> stringResource(R.string.offer_playlists)
    SourceOffer.Recommendations -> stringResource(R.string.offer_recommendations)
    SourceOffer.Discover -> stringResource(R.string.offer_discover)
    SourceOffer.Lyrics -> stringResource(R.string.offer_lyrics)
    SourceOffer.Comments -> stringResource(R.string.offer_comments)
    SourceOffer.Details -> stringResource(R.string.offer_details)
    SourceOffer.Downloads -> stringResource(R.string.offer_downloads)
    SourceOffer.QualityLevels -> stringResource(R.string.offer_quality, stringResource(streamingQualityName(line.level ?: StreamingQuality.Lossless)))
    SourceOffer.RemotePlayback -> stringResource(R.string.offer_remote, service)
}

/**
 * The update notice (docs/ui.md, v0.0.10): a community plugin older than the copy in this
 * release's Community Plugins says so, with Download opening them when the core gives their
 * address (no button without it).
 */
@Composable
fun SourceUpdateNotice(plugin: PluginSummary, sources: SourcesSnapshot, modifier: Modifier = Modifier) {
    val update = SourceOffers.update(plugin) ?: return
    val context = LocalContext.current
    val overlays = LocalOverlays.current
    val noApp = stringResource(R.string.link_no_app)
    val url = SourceOffers.communityPluginsUrl(sources)
    Notice(
        stringResource(R.string.source_update_notice, update),
        modifier,
        action = url?.let { link -> stringResource(R.string.action_download) to { if (!openLinkIntent(context, link)) overlays.toast(noApp) } },
    )
}

/**
 * Add Account… (ADR-0029 §1): the source's sign-in steps, begun with `AddAccount`, after asking
 * which way to sign in when it offers several. The new account becomes the active one.
 */
@Composable
private fun rememberAddAccount(plugin: PluginSummary): () -> Unit {
    val overlays = LocalOverlays.current
    val signIn = rememberSignIn()
    val signInTitle = stringResource(R.string.sign_in_title, plugin.name)
    val methodLabels = plugin.authMethods.map { stringResource(signInLabel(it)) }
    return {
        if (plugin.authMethods.size == 1) {
            signIn.addAccount(plugin, plugin.authMethods.single())
        } else {
            overlays.showActions(
                signInTitle,
                null,
                plugin.authMethods.mapIndexed { i, method -> SheetAction(methodLabels[i], signInIcon(method)) { signIn.addAccount(plugin, method) } },
            )
        }
    }
}

/**
 * A source page's Accounts button (docs/ui.md, "Accounts"; ADR-0029 §1), beside "Signed in as …"
 * under its name: a menu of every account, the active one checked (choosing another switches to
 * it), Add Account… and Sign Out for the active account (the next one becomes active). The same
 * accounts and actions as Settings › Sources.
 */
@Composable
fun AccountsButton(plugin: PluginSummary) {
    if (!Accounts.listed(plugin)) return
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val addAccount = rememberAddAccount(plugin)
    val title = stringResource(R.string.accounts_title)
    JfButton(title, {
        overlays.showSheet(title) { dismiss ->
            // The menu follows the core while it is open (a switch, a sign-out).
            val now by graph.store.state.collectAsState()
            val current = now.sources.plugins.firstOrNull { it.id == plugin.id } ?: plugin
            Column(Modifier.selectableGroup()) {
                Accounts.of(current).forEach { account ->
                    ChoiceRow(account.name, account.active, {
                        Accounts.choose(current, account)?.let(graph::send)
                        dismiss()
                    })
                }
            }
            if (Accounts.canAdd(current)) {
                ActionRow(stringResource(R.string.account_add), R.drawable.ic_add) {
                    dismiss()
                    addAccount()
                }
            }
            Accounts.of(current).firstOrNull { it.active }?.let { active ->
                ActionRow(stringResource(R.string.action_sign_out), R.drawable.ic_logout) {
                    dismiss()
                    graph.send(Accounts.signOut(current, active))
                }
            }
        }
    }, icon = R.drawable.ic_artist, menu = true)
}

/**
 * A source's accounts (docs/ui.md, "Sources, accounts and For You"; ADR-0029 §1): each by the name
 * the service gave (never the core's id), the active one checked; choosing another switches to it,
 * and its likes and playlists follow. Each has Sign Out; the next account becomes active.
 */
@Composable
private fun SourceAccounts(plugin: PluginSummary) {
    val graph = LocalGraph.current
    val colors = Jf.colors
    Column(Modifier.fillMaxWidth().padding(top = 4.dp)) {
        JfText(stringResource(R.string.accounts_title), style = JfType.label, color = colors.ink90, modifier = Modifier.semantics { heading() })
        Column(Modifier.selectableGroup()) {
            Accounts.of(plugin).forEach { account ->
                val signOutLabel = stringResource(R.string.account_sign_out_a11y, account.name)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    ChoiceRow(account.name, account.active, { Accounts.choose(plugin, account)?.let(graph::send) }, Modifier.weight(1f), inset = 0.dp)
                    JfButton(
                        stringResource(R.string.action_sign_out),
                        { graph.send(Accounts.signOut(plugin, account)) },
                        kind = ButtonKind.Small,
                        description = signOutLabel,
                    )
                }
            }
        }
    }
}

/**
 * One installed source in Settings › Sources › Installed, inline as on Jellyfesh Web (docs/ui.md,
 * "Settings"): its icon, name and badge with Enabled ([PluginHead]); "Version 1.2.0 · Author"; "Signed in
 * as …" or "Not signed in"; then Sign In (each way it offers) or Sign Out, Settings (its own settings,
 * with Save, in a sheet) and Uninstall…, which asks first.
 */
@Composable
fun InstalledSource(plugin: PluginSummary, modifier: Modifier = Modifier) {
    val graph = LocalGraph.current
    val overlays = LocalOverlays.current
    val signIn = rememberSignIn()
    val addAccount = rememberAddAccount(plugin)
    val colors = Jf.colors
    val uninstallTitle = stringResource(R.string.source_uninstall_title, plugin.name)
    val uninstallBody = stringResource(R.string.source_uninstall_body)
    val uninstallLabel = stringResource(R.string.action_uninstall)
    val signInTitle = stringResource(R.string.sign_in_title, plugin.name)
    val methodLabels = plugin.authMethods.map { stringResource(signInLabel(it)) }
    Column(modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        PluginHead(plugin)
        JfText(stringResource(R.string.source_version, plugin.version, plugin.author), style = JfType.caption, color = colors.ink50)
        val account = plugin.account
        when {
            account != null -> JfText(stringResource(R.string.source_signed_in, account), style = JfType.small, color = colors.ink70)
            plugin.authMethods.isNotEmpty() -> JfText(stringResource(R.string.source_not_signed_in), style = JfType.small, color = colors.ink70)
        }
        if (plugin.vendorPlayback) JfText(stringResource(R.string.source_vendor_playback), style = JfType.small, color = colors.ink70)
        SourceUpdateNotice(plugin, graph.store.state.value.sources, Modifier.padding(top = 4.dp))
        // Its accounts (ADR-0029 §1): the active one checked, choosing another switches to it.
        if (Accounts.listed(plugin)) SourceAccounts(plugin)
        WrapRow(Modifier.fillMaxWidth().padding(top = 4.dp)) {
            when {
                // Add Account…: the source's sign-in steps, after which the new account is active.
                Accounts.listed(plugin) && Accounts.canAdd(plugin) -> JfButton(stringResource(R.string.account_add), addAccount, icon = R.drawable.ic_add)
                account != null && !Accounts.listed(plugin) -> JfButton(stringResource(R.string.action_sign_out), { graph.send(Command.Logout(plugin.id)) }, icon = R.drawable.ic_logout)
                plugin.authMethods.size == 1 -> JfButton(stringResource(R.string.action_sign_in), { signIn.start(plugin, plugin.authMethods.single()) }, style = ButtonStyle.Accent)
                plugin.authMethods.isNotEmpty() -> JfButton(stringResource(R.string.action_sign_in), {
                    overlays.showActions(
                        signInTitle,
                        null,
                        plugin.authMethods.mapIndexed { i, method -> SheetAction(methodLabels[i], signInIcon(method)) { signIn.start(plugin, method) } },
                    )
                }, style = ButtonStyle.Accent)
            }
            if (SettingsSchema.hasFields(plugin.settingsSchemaJson)) {
                JfButton(stringResource(R.string.source_settings), {
                    overlays.showSheet(plugin.name) { PluginSettingsPanel(plugin) }
                }, icon = R.drawable.ic_settings)
            }
            JfButton(stringResource(R.string.action_uninstall_ask), {
                overlays.confirm(uninstallTitle, uninstallBody, uninstallLabel, destructive = true) {
                    graph.send(Command.UninstallPlugin(plugin.id))
                }
            }, style = ButtonStyle.Danger)
        }
    }
}

fun signInLabel(method: AuthMethod): Int = when (method) {
    AuthMethod.Qr -> R.string.sign_in_qr
    AuthMethod.Oauth -> R.string.sign_in_browser
    AuthMethod.CookieImport -> R.string.sign_in_cookies
    AuthMethod.PasswordExchange -> R.string.sign_in_password
    AuthMethod.ApiKey -> R.string.sign_in_api_key
}

private fun signInIcon(method: AuthMethod): Int = when (method) {
    AuthMethod.Qr -> R.drawable.ic_qr
    AuthMethod.Oauth -> R.drawable.ic_external
    else -> R.drawable.ic_shield
}

/**
 * A level of a source's catalogue (`Command.Browse`, page by page; [BrowseModel]): its root, or an
 * album, artist, playlist or folder. An album or playlist gets the full page, as Jellyfesh Web and
 * the library's album page show it: the artwork, what it is, the title, the artist in accent text,
 * the song count, Play, Shuffle and More (Play Next, Play Last, Open in {Service}), the songs
 * (numbered on an album) and "12 songs, 48 minutes"; when none of its songs plays here, Open in
 * {Service} is its main action. Other levels show their title and rows, with the More menu (Play,
 * Shuffle, Play Next, Play Last, Open in {Service}) in the top bar. A source that asks for
 * attribution says "Content from {Service}" under the title. A page the source did not answer
 * says so with its error; an empty one says "Nothing Here".
 */
@Composable
fun SourceBrowseScreen(screen: Screen.SourceBrowse, state: CoreState) {
    val graph = LocalGraph.current
    val nav = LocalNav.current
    val actions = rememberTrackActions()
    val context = LocalContext.current
    val pluginId = screen.pluginId
    val node = screen.node
    var browse by remember(pluginId, node) { mutableStateOf(BrowseState()) }
    LaunchedEffect(pluginId, node) {
        // Listening first, so the answer to the first page cannot slip past.
        launch(start = CoroutineStart.UNDISPATCHED) {
            graph.store.signals.collect { event ->
                browse = when (event) {
                    is CoreEvent.BrowsePage -> BrowseModel.onPage(browse, event.update)
                    is CoreEvent.CommandFailed -> BrowseModel.onFailed(browse, event.id, describeFailure(context, event.error))
                    else -> browse
                }
            }
        }
        if (browse.items.isEmpty() && !browse.loading) browse = BrowseModel.loadMore(browse, pluginId, node, graph::send)
    }
    val collection = BrowseModel.isCollection(screen.kind) && node != null
    // A folder a source did not say the kind of is browsed as a folder (the core lists it so).
    val container = node?.let { CollectionRef.Source(pluginId, it, screen.kind ?: ItemKind.Folder) }
    // A followed playlist whose songs its service lists only there (ADR-0024): Play and Shuffle
    // still start it, in the service.
    val songsElsewhere = screen.kind == ItemKind.Playlist && node != null && SourceLibraryModel.songsOnlyInService(state.sourceLibrary, pluginId, node)
    // An album's or artist's page (Go to Album, Go to Artist): its picture and notes or biography
    // from the source's details (ADR-0022).
    val kind = screen.kind
    val describes = state.sources.plugins.firstOrNull { it.id == pluginId }?.details == true
    val detailsItem = if (node != null && describes && (kind == ItemKind.Album || kind == ItemKind.Artist)) ItemRef.Source(pluginId, kind, node) else null
    val details = rememberDetails(detailsItem)
    // Until the source has answered, the picture is the one on the card that opened the page.
    val origin = rememberOrigin()
    val picture = ArtKey.of(screen.artwork) ?: ArtKey.of(details.page?.image) ?: origin?.art
    val first = rememberCascade(browse.items.isNotEmpty())
    val infoAction = detailsItem?.let { actions.getInfoAction(it, KnownInfo(screen.title, screen.subtitle, source = pluginId)) }
    val link = Links.openable(screen.link)
    val credit = Links.attributedService(state.sources, pluginId)?.let { stringResource(R.string.source_attribution, it) }
    val numbers = remember(browse.items, screen.kind) { BrowseModel.numbers(browse, screen.kind) }
    val listState = rememberLazyListState()
    val headerGone by remember { derivedStateOf { listState.firstVisibleItemIndex > 1 } }
    val playing = state.nowPlaying?.track
    val moreLabel = stringResource(R.string.action_more)
    val source = state.sources.plugins.filter { it.id == pluginId }
    // Pull to refresh, or Refresh in More (ADR-0044): the first page afresh, answered to the
    // Refresh's id, replaces the rows when it comes.
    val refresh = rememberPageRefresh({ RefreshPage.Source(pluginId, node, screen.kind) }, onSent = { browse = BrowseModel.refreshing(browse, it) })
    val refreshAction = SheetAction(stringResource(R.string.action_refresh), R.drawable.ic_refresh) { refresh.refresh() }
    Box(Modifier.fillMaxSize()) {
        PullToRefresh(refresh.refreshing, onRefresh = refresh::refresh) {
            LazyColumn(state = listState, modifier = Modifier.fillMaxSize().fadeUnderTop(barFade()), contentPadding = listPadding()) {
                item(key = "bar-space") { Box(Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(top = 56.dp)) }
                if (collection && container != null) {
                    item(key = "header") {
                        val songs = browse.tracks.size.takeIf { browse.complete && it > 0 }
                        AlbumHeader(
                            art = picture,
                            title = screen.title,
                            artist = screen.subtitle?.takeIf { it.isNotBlank() },
                            details = songs?.let { pluralStringResource(R.plurals.count_songs, it, it) },
                            onArtist = null,
                            kind = stringResource(if (screen.kind == ItemKind.Album) R.string.kind_album else R.string.kind_playlist),
                            note = credit,
                        )
                    }
                    if (songsElsewhere) {
                        item(key = "songs-elsewhere") {
                            val service = state.sources.plugins.firstOrNull { it.id == pluginId }?.name ?: pluginId
                            Notice(stringResource(R.string.source_playlist_songs_elsewhere, service, service))
                        }
                    }
                    item(key = "actions") {
                        when {
                            browse.playable || songsElsewhere -> PlayButtons(
                                onPlay = { graph.send(Command.PlayCollection(container, 0, false)) },
                                onShuffle = { graph.send(Command.PlayCollection(container, 0, true)) },
                                Modifier.part(2),
                            ) {
                                JfIconButton(R.drawable.ic_more, moreLabel, {
                                    actions.showForCollection(screen.title, screen.subtitle, container, withPlay = false, link = screen.link, extra = listOfNotNull(infoAction, refreshAction))
                                }, kind = IconKind.Page)
                            }
                            // None of its songs plays here: its service is where they play.
                            BrowseModel.opensLink(browse, screen.link) && link != null -> Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                                JfButton(actions.openInLabel(pluginId), { actions.openLink(link) }, style = ButtonStyle.Accent, icon = R.drawable.ic_external)
                            }
                            link != null -> Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                                JfIconButton(R.drawable.ic_more, moreLabel, {
                                    actions.showSheetActions(screen.title, screen.subtitle, listOfNotNull(actions.openLinkAction(screen.link, pluginId), refreshAction))
                                }, kind = IconKind.Page)
                            }
                        }
                    }
                } else {
                    // An artist's picture above the name.
                    if (kind == ItemKind.Artist && picture != null) {
                        item(key = "picture") {
                            Box(Modifier.fillMaxWidth().padding(top = 8.dp), contentAlignment = Alignment.Center) {
                                org.jellyfesh.android.ui.components.ArtworkImage(
                                    picture, screen.title, 160.dp, androidx.compose.foundation.shape.CircleShape,
                                    Modifier.perch(rememberPagePerch(), picture, screen.title, 80.dp),
                                )
                            }
                        }
                    }
                    // "Content from {Service}" for a source whose terms ask for the credit; on the source's
                    // own page, "Signed in as …" and its Accounts button (ADR-0029 §1).
                    item(key = "title") {
                        val own = source.firstOrNull()?.takeIf { node == null }
                        ScreenTitle(screen.title, subtitle = listOfNotNull(own?.let { pluginStatus(it) }, credit).joinToString("\n").ifEmpty { null }) {
                            own?.let { AccountsButton(it) }
                        }
                    }
                }
                // Android 17: a source on the home network needs Local Network access (after the
                // header, which the top bar's title follows).
                item(key = "local-network") { LocalNetworkNotice(source) }
                details.page?.description?.takeIf { it.isNotBlank() }?.let { text ->
                    item(key = "blurb") { Blurb(text, Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) }
                }
                itemsIndexed(browse.items, key = { i, it -> "$i-${it.id}" }) { i, item ->
                    val action = SourceItems.mainAction(item, browse.items)
                    Box(Modifier.cascades(first, i)) {
                        SourceItemRow(item, playing, action, onMore = sourceItemMenu(item, actions), number = numbers.getOrNull(i)) {
                            runItemAction(action, graph::send, nav::push, actions::openLink)
                        }
                    }
                }
                val error = browse.error
                when {
                    browse.unavailable -> item(key = "state") { Notice(stringResource(R.string.not_available_yet)) }
                    error != null -> item(key = "state") { Notice(error, warning = true, title = stringResource(R.string.browse_failed_title)) }
                    // Asking, or about to ask, for the first page.
                    browse.loading || (browse.items.isEmpty() && browse.nextPage == 0) -> item(key = "state") { LoadingRow() }
                    browse.nextPage != null && browse.items.isNotEmpty() -> item(key = "state") {
                        Row(Modifier.padding(16.dp)) { JfButton(stringResource(R.string.action_load_more), { browse = BrowseModel.loadMore(browse, pluginId, node, graph::send) }, kind = ButtonKind.Small) }
                    }
                    browse.items.isEmpty() -> item(key = "state") { EmptyState(R.drawable.ic_folder, stringResource(R.string.browse_empty), null) }
                }
                // "12 songs, 48 minutes" once every page has arrived.
                if (collection && browse.complete && error == null && browse.tracks.isNotEmpty()) {
                    item(key = "footer") { SongsFooter(browse.tracks.size, browse.totalMs) }
                }
                // A source's own page: the update notice, and what it gives Jellyfesh at its end.
                if (node == null) {
                    source.firstOrNull()?.let { plugin ->
                        item(key = "update") { SourceUpdateNotice(plugin, state.sources) }
                        item(key = "offers") { SourceOffersList(plugin) }
                    }
                }
            }
        }
        BackBar(onBack = nav::back, title = screen.title.takeIf { collection && headerGone }, modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars)) {
            if (!collection && container != null) {
                JfIconButton(R.drawable.ic_more, moreLabel, {
                    actions.showForCollection(screen.title, null, container, link = screen.link, extra = listOfNotNull(infoAction, refreshAction))
                }, kind = IconKind.Page)
            }
        }
    }
}
