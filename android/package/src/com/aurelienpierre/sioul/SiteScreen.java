// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Message;
import android.text.Editable;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.util.Log;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.Menu;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.ConsoleMessage;
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.JsPromptResult;
import android.webkit.JsResult;
import android.webkit.PermissionRequest;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.LinearLayout;
import android.widget.PopupMenu;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * A site of Sioul's, inside Sioul on Android (docs/android.md, "Sites"): a
 * screen of Sioul's own around the system's web view, one site at a time,
 * over Sioul's window, in its task (one entry in Recents). Rust opens it
 * where this device's web view can carry the site (crates/sioul-app/src/
 * siteview.rs, through {@link SiteWeb#call}) and gives it the site, Sioul's
 * colours and its words in Sioul's language: Java keeps none of its own but
 * an English fallback.
 *
 * <p>A slim bar always in sight: back, the site's name and the host of the
 * page shown (the committed page's, never one only asked for), reload, and a
 * menu: what the site asked for and did not get, Open in the browser, Share
 * the page's address, Find in the page, Close this window (a pop-up's),
 * Close. Back goes back in the site, then closes the screen. A rotation, a
 * split screen or a keyboard attached keeps the page (the manifest's
 * {@code configChanges}); the bar and the page keep out of the system's bars
 * and above the soft keyboard.
 *
 * <p>Every site shares the web view's one store of this process, on this
 * device alone (no backup, no transfer: res/xml/sioul_data_extraction_rules.xml):
 * a site left and opened again is still signed in, after Android ended the
 * process too, and the page shown then is loaded again ({@link SiteWeb#kept}).
 * An upload goes through Android's file chooser, what it hands back
 * checked ({@link SiteWeb#chosen}); a download is asked about first, then
 * fetched by Sioul itself in the site's session ({@link SiteDownload}),
 * into Downloads or a folder chosen, a line under the bar following it; a
 * pop-up a site opens at a tap shows over its page and goes when the page
 * closes it; a link the person taps to another site, or a new tab's first
 * page on another site, opens in the browser ({@link SiteWeb#where}); the
 * bar's first line is the site's name on its own domain, else the host
 * shown ({@link SiteWeb#bar}). The camera, the microphone and the location
 * are refused in this phase, the menu saying the site asked. A page whose
 * drawing process ends closes the screen, or comes back at its return
 * when it ended behind; Sioul goes on. Whatever brings Sioul up as its
 * icon does closes the screen (the manifest's finishOnTaskLaunch), but
 * while the window asks for a fill: the screen is under the window then,
 * its task's root, which Android spares; it comes back once the window has
 * its answer.
 *
 * <p>A login from Bitwarden (docs/sites.md, "Bitwarden"): where a Bitwarden
 * account is set on this device, the menu has Fill from Bitwarden and
 * Choose a login…. The screen asks Rust ({@link #nativeFill}, in the
 * window's process; Rust loaded first, as the receivers load it, where
 * Android made the screen again without the window) with the committed
 * address of the page in front, never one a page's script gave. The vault
 * open and one login for the site: Rust hands back the whole call that
 * fills the page. Else the window comes forward over the screen
 * ({@link #toWindow}) with its own unlock card or chooser, and brings the
 * screen back once answered ({@link #comeBack}), where it takes the login
 * chosen from Rust. The call runs only while the page in front is still at
 * the scheme, host and port asked ({@link SiteWeb#sameOrigin}), as recorded
 * and as its web view says it, in its main frame, by the one
 * {@code evaluateJavascript} of Sioul's Java, and the call itself fills
 * nothing in a document of another origin; it is never kept, logged, put
 * in an intent or in a saved state. A screen that goes while its fill waits
 * tells Rust, which drops the request and closes the window's card.
 *
 * <p>Safety: https pages only, mixed content never; no file or content
 * access from a page or a service worker; third-party cookies refused; no
 * JavaScript interface and no message channel from a page: the fill's call
 * goes one way, into the page; not exported, its one extra checked
 * ({@link SiteWeb.Opening#of}); nothing of a page in the log (no address,
 * no cookie, not its console); not pictured in Recents.
 */
public final class SiteScreen extends Activity
{
    /** The one extra Rust gives: the site, Sioul's colours and words, as JSON ({@link SiteWeb.Opening}). */
    static final String SITE = "com.aurelienpierre.sioul.extra.SITE";
    /** The page shown, kept in the screen's saved state. */
    private static final String SHOWN = "shown";
    /** Android's "Save as", for a file the person saves where they choose. */
    private static final int SAVE_AS = 4401;
    /** Files a page offers while one is asked about or fetched: three wait, at most (review F4). */
    private static final int OFFERS = 3;
    /** Android's file chooser, for a page's upload: its requests' codes, one per request, from here. */
    private static final int FILES = 4301;
    private static final int FILES_SPAN = 64;

    private SiteWeb.Opening site;
    /** The bar's two lines: the site's name and the host, or another site's host and "from" the site (SiteWeb.bar). */
    private TextView title;
    private TextView host;
    private FrameLayout pages;
    private LinearLayout finding;
    private EditText findField;
    private TextView findCount;
    private ImageButton more;
    /** The site's page. */
    private WebView view;
    /** A window the page opened, shown over it; null when none. */
    private WebView popup;
    /** Whether that window is a new tab (a link with target="_blank"), not a pop-up with a size. */
    private boolean popupTab;
    /** The address of the page each shows, as committed: never a navigation only asked for. */
    private String committed = "";
    private String popupCommitted = "";
    /** A page's upload waiting for the chooser, and the code of the one request it answers. */
    private ValueCallback<Uri[]> files;
    private int filesAsked = FILES;
    /** What the site asked for and did not get. */
    private boolean askedCamera;
    private boolean askedMicrophone;
    private boolean askedLocation;
    private boolean askedMedia;
    /** The page an HTTP sign-in was refused on, said once for it (review S4). */
    private String toldHttpAuth = "";
    /** The service workers' own settings, set once per process (review S3). */
    private static boolean workersSet;
    /** The page's drawing process ended: the screen goes. */
    private boolean ended;
    /** A web view was made in this screen: until then, nothing is asked of the web view (review L5). */
    private boolean madeView;
    /** The screen is in front (resumed): a drawing process that ends behind it is said nothing (review L2). */
    private boolean inFront;
    /** The page's drawing process ended while the screen was behind: loaded again at its return. */
    private boolean againAtReturn;
    /** A page's dialog shown, and when the last one went: a second within a second is refused (review N5). */
    private boolean dialogShown;
    private long dialogGone;
    /** The page a refused navigation was said for: said once a page (review N5). */
    private String toldRefused;
    /** The site's view refused by its protection service: said once a page (SiteWeb.Refusals). */
    private final SiteWeb.Refusals refusals = new SiteWeb.Refusals();
    /** A file being fetched (SiteDownload), or null; its line under the bar. */
    private SiteDownload.Job fetching;
    private LinearLayout fetchRow;
    private TextView fetchLine;
    private TextView fetchAction;
    private TextView fetchClose;
    /** The files offered, waiting for their question, in turn; the question shown; the file waiting for "Save as". */
    private final java.util.ArrayDeque<SiteDownload.Offer> offers = new java.util.ArrayDeque<>();
    private AlertDialog asking;
    private SiteDownload.Offer choosing;
    private boolean toldTooMany;
    /** A fill asked through the window: the page it was asked for and its committed address then (no secret); null when none waits. */
    private WebView fillPage;
    private String fillAddress;
    /** A question to Rust about a fill under way: another waits for its answer. */
    private boolean fillAsking;
    /** The screen whose fill the window answers ({@link #askingWindow}), in the window's process. */
    private static java.lang.ref.WeakReference<SiteScreen> waiting = new java.lang.ref.WeakReference<>(null);
    /** The site's screen of this process while it lives, whatever it waits for ({@link #live}). */
    private static java.lang.ref.WeakReference<SiteScreen> alive = new java.lang.ref.WeakReference<>(null);
    /** The window's activity, as Android last resumed it in this process ({@link WindowWatch}): what brings the screen back. */
    private static java.lang.ref.WeakReference<Activity> windowShown = new java.lang.ref.WeakReference<>(null);
    /** Whether the window's activity is watched in this process: once. */
    private static boolean watching;
    /** This screen brought the window forward over itself ({@link #toWindow}) and was not resumed since. */
    private volatile boolean underWindow;

    /**
     * Rust's answer about a fill (crates/sioul-app/src/sitefill.rs,
     * android/main.cpp): verb "ask" {url, mode} or "take" {url}, answered
     * JSON {call}, {window}, {waiting}, {said} or {}. The call holds a
     * password: never kept, never logged.
     *
     * @param verb "ask" or "take"
     * @param json the question ({@link SiteWeb#fillAsked})
     * @return the answer, as JSON text
     */
    static native String nativeFill(String verb, String json);

    @Override
    protected void onCreate(Bundle saved)
    {
        site = SiteWeb.Opening.of(getIntent().getStringExtra(SITE));
        // Sioul's own theme for the menu and the find field, light or dark as Sioul is.
        setTheme(site != null && site.dark ? android.R.style.Theme_DeviceDefault_NoActionBar : android.R.style.Theme_DeviceDefault_Light_NoActionBar);
        super.onCreate(saved);
        if (site == null) {
            Log.w(DoseAlarms.TAG, "Sites: a screen asked without a site it can show; closed.");
            finish();
            return;
        }
        // Made again as its task's root: Android ended Sioul while this screen was under the
        // window for a fill, and the window has gone since; nothing is above it to come back
        // over, and the site is opened again from the window. It closes (review of 22 November
        // 2026, finding 3). A screen made again over the window, as usual, is not the root.
        if (saved != null && isTaskRoot()) {
            finish();
            return;
        }
        synchronized (SiteScreen.class) {
            alive = new java.lang.ref.WeakReference<>(this);
        }
        LinearLayout root = layout();
        setContentView(root);
        // After the content is set: before it the window has no decor yet, and asking it for
        // the bars' controller ends the screen (Android 16; found on a phone, 21 November 2026).
        insets(root);
        // A site's page is not pictured in Recents, as a health card is not (section 10): banks, mail.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU)
            setRecentsScreenshotEnabled(false);
        try {
            // A web view drawing inside Sioul's process would take Sioul with a page's crash (review V1).
            if (SiteWeb.drawsInside()) {
                say(site.word("one_process"));
                browse(site.url);
                finish();
                return;
            }
            view = page();
            madeView = true;
        } catch (RuntimeException e) {
            // No web view after all (turned off meanwhile, or not loading): the browser, as before,
            // and nothing asked of the web view again by this screen, which only closes (review L5).
            Log.w(DoseAlarms.TAG, "Sites: no web view to show the site: " + e.getClass().getSimpleName());
            browse(site.url);
            finish();
            return;
        }
        pages.addView(view, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        String kept = SiteWeb.restored(saved, SHOWN);
        String again = SiteWeb.again(kept, site.domain);
        view.loadUrl(again != null ? again : site.url);
        shownHost();
        // Made again after Android ended Sioul: said, since a form's page comes back empty (review L3).
        if (saved != null)
            fetchSaid(site.word("loaded_again"), false);
    }

    // ---------------------------------------------------------------- The screen

    private int dp(int value)
    {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    /** The bar, the find row, a line, the pages; {@link #insets} then keeps them out of the system's bars and above the keyboard. */
    private LinearLayout layout()
    {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(site.surface);

        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setMinimumHeight(dp(52));
        bar.addView(button(R.drawable.sioul_site_back, site.word("back"), v -> back()));
        LinearLayout titles = new LinearLayout(this);
        titles.setOrientation(LinearLayout.VERTICAL);
        titles.setPadding(dp(4), 0, dp(4), 0);
        title = new TextView(this);
        title.setText(site.name);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setTextSize(16);
        title.setTextColor(site.text);
        title.setSingleLine(true);
        titles.addView(title);
        host = new TextView(this);
        host.setTextSize(13);
        host.setTextColor(site.muted);
        host.setSingleLine(true);
        titles.addView(host);
        lines(false);
        bar.addView(titles, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        bar.addView(button(R.drawable.sioul_site_reload, site.word("reload"), v -> {
            WebView front = front();
            if (front != null)
                front.reload();
        }));
        more = button(R.drawable.sioul_site_more, site.word("more"), v -> menu());
        bar.addView(more);
        root.addView(bar, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        root.addView(findRow(), new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        root.addView(fetchRow(), new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        View line = new View(this);
        line.setBackgroundColor(site.line);
        root.addView(line, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, Math.max(1, dp(1) / 2)));
        pages = new FrameLayout(this);
        pages.setBackgroundColor(site.background);
        root.addView(pages, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        return root;
    }

    /**
     * The system's bars and the keyboard: from Android 11, the window drawn
     * under them (Android 15 does so for every app built for it) and the
     * screen padded by their room, the keyboard's included; before, the
     * window kept within them and resized above the keyboard
     * ({@code adjustResize}). Their icons dark over a light bar.
     */
    @SuppressWarnings("deprecation")
    private void insets(LinearLayout root)
    {
        boolean light = SiteWeb.isLight(site.surface);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((v, given) -> {
                Insets room = given.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                v.setPadding(room.left, room.top, room.right, room.bottom);
                return WindowInsets.CONSUMED;
            });
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars != null) {
                int both = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                bars.setSystemBarsAppearance(light ? both : 0, both);
            }
            // Android 11 to 14 still draw the theme's own colour under the bars: Sioul's (section 10).
            // From 15 the bars are clear, over the screen's own background.
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) {
                getWindow().setStatusBarColor(site.surface);
                getWindow().setNavigationBarColor(site.surface);
            }
        } else {
            getWindow().setStatusBarColor(site.surface);
            getWindow().setNavigationBarColor(site.surface);
            if (light)
                getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
        }
    }

    private ImageButton button(int icon, String said, View.OnClickListener pressed)
    {
        ImageButton button = new ImageButton(this);
        button.setImageResource(icon);
        button.setImageTintList(ColorStateList.valueOf(site.text));
        // The theme's own round ripple at a press.
        TypedValue ripple = new TypedValue();
        if (getTheme().resolveAttribute(android.R.attr.selectableItemBackgroundBorderless, ripple, true))
            button.setBackgroundResource(ripple.resourceId);
        else
            button.setBackgroundResource(0);
        button.setContentDescription(said);
        button.setTooltipText(said);
        button.setMinimumWidth(dp(48));
        button.setMinimumHeight(dp(48));
        button.setOnClickListener(pressed);
        return button;
    }

    /** Find in the page: the words, how many found and which, previous, next, close. */
    private View findRow()
    {
        finding = new LinearLayout(this);
        finding.setOrientation(LinearLayout.HORIZONTAL);
        finding.setGravity(Gravity.CENTER_VERTICAL);
        finding.setPadding(dp(8), 0, 0, 0);
        finding.setVisibility(View.GONE);
        findField = new EditText(this);
        findField.setSingleLine(true);
        findField.setHint(site.word("find"));
        findField.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        findField.setTextColor(site.text);
        findField.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after)
            {
            }

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count)
            {
            }

            @Override
            public void afterTextChanged(Editable s)
            {
                WebView front = front();
                if (front != null)
                    front.findAllAsync(s.toString());
            }
        });
        findField.setOnEditorActionListener((v, action, key) -> {
            WebView front = front();
            if (front != null)
                front.findNext(true);
            return true;
        });
        finding.addView(findField, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        findCount = new TextView(this);
        findCount.setTextColor(site.muted);
        findCount.setPadding(dp(8), 0, dp(4), 0);
        finding.addView(findCount);
        finding.addView(textButton("‹", site.word("previous"), v -> {
            WebView front = front();
            if (front != null)
                front.findNext(false);
        }));
        finding.addView(textButton("›", site.word("next"), v -> {
            WebView front = front();
            if (front != null)
                front.findNext(true);
        }));
        finding.addView(textButton("×", site.word("close"), v -> closeFind()));
        return finding;
    }

    private TextView textButton(String glyph, String said, View.OnClickListener pressed)
    {
        TextView button = new TextView(this);
        button.setText(glyph);
        button.setTextSize(22);
        button.setTextColor(site.text);
        button.setGravity(Gravity.CENTER);
        button.setContentDescription(said);
        button.setTooltipText(said);
        button.setMinimumWidth(dp(48));
        button.setMinimumHeight(dp(48));
        button.setClickable(true);
        button.setFocusable(true);
        button.setOnClickListener(pressed);
        return button;
    }

    private void openFind()
    {
        finding.setVisibility(View.VISIBLE);
        findField.requestFocus();
        InputMethodManager keyboard = getSystemService(InputMethodManager.class);
        if (keyboard != null)
            keyboard.showSoftInput(findField, InputMethodManager.SHOW_IMPLICIT);
        if (findField.length() > 0) {
            WebView front = front();
            if (front != null)
                front.findAllAsync(findField.getText().toString());
        }
    }

    private void closeFind()
    {
        finding.setVisibility(View.GONE);
        findCount.setText("");
        for (WebView page : new WebView[] { view, popup }) {
            if (page != null)
                page.clearMatches();
        }
        InputMethodManager keyboard = getSystemService(InputMethodManager.class);
        if (keyboard != null)
            keyboard.hideSoftInputFromWindow(findField.getWindowToken(), 0);
    }

    /** The bar's menu: what the site asked for, then the browser, sharing, finding, the pop-up, closing. */
    private void menu()
    {
        PopupMenu menu = new PopupMenu(this, more);
        Menu items = menu.getMenu();
        String asked = SiteWeb.askedLine(site, askedCamera, askedMicrophone, askedLocation, askedMedia);
        if (asked != null)
            items.add(Menu.NONE, 0, 0, asked).setEnabled(false);
        // The vault's two lines, only where a Bitwarden account is set on this device (Accounts).
        if (site.vault) {
            items.add(Menu.NONE, 6, 0, site.word("fill"));
            items.add(Menu.NONE, 7, 0, site.word("choose_login"));
        }
        items.add(Menu.NONE, 1, 1, site.word("browser"));
        items.add(Menu.NONE, 2, 2, site.word("share"));
        items.add(Menu.NONE, 3, 3, site.word("find"));
        if (popup != null)
            items.add(Menu.NONE, 4, 4, site.word("close_window"));
        items.add(Menu.NONE, 5, 5, site.word("close"));
        menu.setOnMenuItemClickListener(item -> {
            switch (item.getItemId()) {
            case 1:
                browse(shown());
                return true;
            case 2:
                share(shown());
                return true;
            case 3:
                openFind();
                return true;
            case 4:
                closePopup();
                return true;
            case 5:
                finish();
                return true;
            case 6:
                fill("fill");
                return true;
            case 7:
                fill("choose");
                return true;
            default:
                return false;
            }
        });
        menu.show();
    }

    /** The page in front: the pop-up while it shows, else the site's. */
    private WebView front()
    {
        return popup != null ? popup : view;
    }

    /** The address of the page in front, as committed; the site's own before any. */
    private String shown()
    {
        String address = popup != null ? popupCommitted : committed;
        return SiteWeb.isHttps(address) ? address : site.url;
    }

    /**
     * The bar's two lines for the page in front, as committed: the site's
     * name over its host on the site's own domain, else that host over
     * "from" the site (SiteWeb.bar); "…" before it has one.
     */
    private void shownHost()
    {
        if (title == null || host == null)
            return;
        SiteWeb.Bar bar = SiteWeb.bar(site.name, site.domain, popup != null ? popupCommitted : committed, site.word("from"));
        title.setText(bar.first);
        host.setText(bar.second);
        lines(bar.hostFirst);
    }

    /** The line that holds a host is cut on the left, read left to right: its registrable part, at its end, stays in sight. */
    private void lines(boolean hostFirst)
    {
        TextView hostLine = hostFirst ? title : host;
        TextView other = hostFirst ? host : title;
        hostLine.setEllipsize(TextUtils.TruncateAt.START);
        hostLine.setTextDirection(View.TEXT_DIRECTION_LTR);
        other.setEllipsize(TextUtils.TruncateAt.END);
        other.setTextDirection(View.TEXT_DIRECTION_FIRST_STRONG);
    }

    /** An address in the browser, or another app that opens it; said when none does. */
    private void browse(String address)
    {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(address)).addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (ActivityNotFoundException e) {
            say(site.word("no_browser"));
        }
    }

    /** A mail or telephone address, tapped in a page: the app for it, never another scheme. */
    private void hand(String address)
    {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(address)));
        } catch (ActivityNotFoundException e) {
            say(site.word("no_browser"));
        }
    }

    /** The page's address shared, through Android's share sheet. */
    private void share(String address)
    {
        Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, address);
        try {
            startActivity(Intent.createChooser(send, null));
        } catch (ActivityNotFoundException e) {
            say(site.word("no_browser"));
        }
    }

    private void say(String words)
    {
        Toast.makeText(getApplicationContext(), words, Toast.LENGTH_LONG).show();
    }

    // ---------------------------------------------------------------- A login from Bitwarden

    /**
     * Fill from Bitwarden ({@code "fill"}) or Choose a login…
     * ({@code "choose"}), for the page in front: asked of Rust with the
     * address its web view committed, never one a page's script gave. A
     * page with no https address committed is not asked for.
     */
    private void fill(String mode)
    {
        WebView page = front();
        String address = page == popup ? popupCommitted : committed;
        if (page == null || fillAsking)
            return;
        if (!SiteWeb.isHttps(address)) {
            say(site.word("fill_https"));
            return;
        }
        fillQuestion("ask", SiteWeb.fillAsked(address, mode), page, address);
    }

    /** Back from the window: its answer taken, with the address of the page in front now. */
    private void takeFill()
    {
        WebView page = fillPage;
        String address = fillAddress;
        if (page == null || fillAsking)
            return;
        WebView front = front();
        fillQuestion("take", SiteWeb.fillAsked(front == popup ? popupCommitted : committed, null), page, address);
    }

    /**
     * A question to Rust on a thread of its own, since Rust may have to be
     * loaded first; its answer handled on Android's main thread.
     */
    private void fillQuestion(String verb, String json, WebView page, String address)
    {
        fillAsking = true;
        Context context = getApplicationContext();
        new Thread(() -> {
            String answer = rust(context, verb, json);
            runOnUiThread(() -> {
                fillAsking = false;
                answered(answer, page, address);
            });
        }, "sioul-site-fill").start();
    }

    /**
     * Rust's answer, Rust loaded first where Android made this screen again
     * without the window (as the receivers load it); null when it cannot be
     * reached.
     */
    private static String rust(Context context, String verb, String json)
    {
        try {
            DoseAlarms.load(context);
            return nativeFill(verb, json);
        } catch (UnsatisfiedLinkError | RuntimeException e) {
            Log.w(DoseAlarms.TAG, "Sites: the fill could not reach Sioul's library: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /**
     * Rust's answer about a fill: still waiting for the window, nothing yet;
     * the window, brought forward ({@link #toWindow}); else the fill is
     * over: the call run ({@link #run}), or Rust's words said when it gives
     * some.
     */
    private void answered(String json, WebView page, String address)
    {
        JSONObject said;
        try {
            said = new JSONObject(json == null ? "{}" : json);
        } catch (JSONException e) {
            said = new JSONObject();
        }
        // Closed while Rust answered: a request it keeps for the window is dropped, so that no
        // card stays open on the window for no site (review of 22 November 2026, finding 8).
        if (isFinishing() || isDestroyed()) {
            if (said.optBoolean("window", false))
                forgetAsked(getApplicationContext());
            return;
        }
        if (said.optBoolean("waiting", false))
            return;
        if (said.optBoolean("window", false)) {
            toWindow(page, address);
            return;
        }
        forgetFill();
        String call = said.optString("call", "");
        if (!call.isEmpty()) {
            run(page, address, call);
            return;
        }
        String words = said.optString("said", "");
        if (!words.isEmpty())
            say(words);
    }

    /**
     * The one call that fills a login, Rust's whole (its values quoted
     * there), run in the main frame of the page it was asked for, only while
     * that page is in front at the same scheme, host and port
     * ({@link SiteWeb#sameOrigin}), as the screen recorded it and as the web
     * view says it now ({@code getUrl}); else nothing is written and the
     * screen says the page changed. The call holds its own guard too: the
     * page's document compares its own origin with the one asked before
     * anything else (sites.rs, {@code fill_call}), since both addresses
     * here are copies the web view hands after the fact.
     */
    private void run(WebView page, String address, String call)
    {
        WebView front = front();
        if (front == null || front != page || !SiteWeb.sameOrigin(address, front == popup ? popupCommitted : committed) || !SiteWeb.sameOrigin(address, page.getUrl())) {
            say(site.word("fill_changed"));
            return;
        }
        page.evaluateJavascript(call, null);
    }

    /**
     * The window brought forward over this screen, in Sioul's task: the
     * window's own activity (the launcher's, singleTop) moved to the front
     * ({@code FLAG_ACTIVITY_REORDER_TO_FRONT}), never made twice, and made
     * again where Android ended it. It asks there (its unlock card, its
     * chooser), then brings this screen back ({@link #comeBack}). The
     * screen is under the window until it resumes. Without the window's
     * activity, the request Rust keeps is dropped, as when the screen goes.
     */
    private void toWindow(WebView page, String address)
    {
        Intent launcher = getPackageManager().getLaunchIntentForPackage(getPackageName());
        ComponentName window = launcher == null ? null : launcher.getComponent();
        if (window == null) {
            Log.w(DoseAlarms.TAG, "Sites: the window's activity was not found for a fill.");
            forgetAsked(getApplicationContext());
            return;
        }
        watchWindow(getApplication(), window);
        fillPage = page;
        fillAddress = address;
        synchronized (SiteScreen.class) {
            waiting = new java.lang.ref.WeakReference<>(this);
        }
        underWindow = true;
        try {
            startActivity(new Intent().setComponent(window).addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT));
        } catch (ActivityNotFoundException e) {
            underWindow = false;
            forgetFill();
            forgetAsked(getApplicationContext());
        }
    }

    /** No fill waits any more: neither this screen's page nor the window's answer. */
    private void forgetFill()
    {
        fillPage = null;
        fillAddress = null;
        synchronized (SiteScreen.class) {
            if (waiting.get() == this)
                waiting = new java.lang.ref.WeakReference<>(null);
        }
    }

    /**
     * Rust told that the fill asked no longer waits (the screen closing, the
     * window not found; sitefill.rs, verb "forget"): its request and any login
     * chosen for it dropped, and the window's card closed. On a thread of its
     * own, as every question to Rust.
     */
    private static void forgetAsked(Context context)
    {
        new Thread(() -> rust(context, "forget", "{}"), "sioul-site-fill").start();
    }

    /**
     * The window answered a fill (a login chosen, or cancel: Rust's verb
     * "site-fill-back"): the screen that asked brought back forward, in
     * Sioul's task ({@code FLAG_ACTIVITY_REORDER_TO_FRONT}: that same
     * screen, never a new one), where it takes the answer as it resumes.
     * Started from the window's own activity, on its main thread, the way
     * {@link #toWindow} starts the window: until Android 10, the flag moves
     * an activity only for a start from an activity of its task (review of
     * 22 November 2026, finding 4). From the application's context, with
     * {@code FLAG_ACTIVITY_NEW_TASK}, where the window's activity is not
     * known. Nothing when that screen is gone. Any thread.
     *
     * @param context the application's context
     * @return whether the screen was asked to come back
     */
    static boolean comeBack(Context context)
    {
        if (askingWindow() == null)
            return false;
        Activity window = theWindow();
        if (window != null) {
            window.runOnUiThread(() -> {
                try {
                    window.startActivity(new Intent(window, SiteScreen.class).addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT));
                } catch (RuntimeException e) {
                    Log.w(DoseAlarms.TAG, "Sites: the site's screen could not come back: " + e.getClass().getSimpleName());
                }
            });
            return true;
        }
        try {
            context.startActivity(new Intent(context, SiteScreen.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT));
            return true;
        } catch (RuntimeException e) {
            Log.w(DoseAlarms.TAG, "Sites: the site's screen could not come back: " + e.getClass().getSimpleName());
            return false;
        }
    }

    /**
     * The window's activity while it lives in this process, as Android last
     * resumed it; null when none is known.
     *
     * @return the window's activity, or null
     */
    static Activity theWindow()
    {
        Activity window;
        synchronized (SiteScreen.class) {
            window = windowShown.get();
        }
        return window == null || window.isFinishing() || window.isDestroyed() ? null : window;
    }

    /** The window's activity watched in this process from now on, once: {@link WindowWatch}. */
    private static synchronized void watchWindow(android.app.Application application, ComponentName window)
    {
        if (watching || application == null)
            return;
        watching = true;
        application.registerActivityLifecycleCallbacks(new WindowWatch(window));
    }

    /**
     * Keeps the window's activity (the launcher's component) as Android
     * resumes it, and lets it go as it is destroyed: {@link #comeBack}
     * starts the screen from it. Qt's own reference to it is not Sioul's to
     * read.
     */
    private static final class WindowWatch implements android.app.Application.ActivityLifecycleCallbacks
    {
        private final ComponentName window;

        WindowWatch(ComponentName window)
        {
            this.window = window;
        }

        @Override
        public void onActivityResumed(Activity activity)
        {
            if (window.equals(activity.getComponentName())) {
                synchronized (SiteScreen.class) {
                    windowShown = new java.lang.ref.WeakReference<>(activity);
                }
            }
        }

        @Override
        public void onActivityDestroyed(Activity activity)
        {
            synchronized (SiteScreen.class) {
                if (windowShown.get() == activity)
                    windowShown = new java.lang.ref.WeakReference<>(null);
            }
        }

        @Override
        public void onActivityCreated(Activity activity, Bundle saved) {}

        @Override
        public void onActivityStarted(Activity activity) {}

        @Override
        public void onActivityPaused(Activity activity) {}

        @Override
        public void onActivityStopped(Activity activity) {}

        @Override
        public void onActivitySaveInstanceState(Activity activity, Bundle out) {}
    }

    /**
     * The screen that brought the window forward for a fill, while it lives
     * and the fill waits: below the window, or coming back; null when none.
     *
     * @return the screen, or null
     */
    static SiteScreen askingWindow()
    {
        SiteScreen screen;
        synchronized (SiteScreen.class) {
            screen = waiting.get();
        }
        return screen == null || screen.isFinishing() || screen.isDestroyed() ? null : screen;
    }

    /**
     * The site's screen of this process while it lives, whatever it waits
     * for; null when none is known here (none made, or Android ended the
     * process since: a record it left under the window has no screen yet).
     *
     * @return the screen, or null
     */
    static SiteScreen live()
    {
        SiteScreen screen;
        synchronized (SiteScreen.class) {
            screen = alive.get();
        }
        return screen == null || screen.isFinishing() || screen.isDestroyed() ? null : screen;
    }

    /**
     * Whether this screen brought the window forward over itself for a fill
     * and was not resumed since: it is under the window.
     *
     * @return whether it is under the window
     */
    boolean isUnderWindow()
    {
        return underWindow;
    }

    // ---------------------------------------------------------------- The pages

    /** A web view for the site's page, or for a window it opened: the same settings, the same store. */
    private WebView page()
    {
        WebView page = new WebView(this);
        WebSettings settings = page.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        // Nothing of this device's files reaches a page (file:// and content:// are off;
        // a page's file:// reaching others is off by default for apps built after 2012).
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        // On, so that a request is heard (and said in the menu), then refused.
        settings.setGeolocationEnabled(true);
        // A window opens only at a tap, through onCreateWindow.
        settings.setSupportMultipleWindows(true);
        settings.setJavaScriptCanOpenWindowsAutomatically(false);
        settings.setSupportZoom(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        settings.setUseWideViewPort(true);
        settings.setLoadWithOverviewMode(true);
        settings.setMediaPlaybackRequiresUserGesture(true);
        settings.setUserAgentString(SiteWeb.userAgent(settings.getUserAgentString()));
        CookieManager cookies = CookieManager.getInstance();
        cookies.setAcceptCookie(true);
        // Refused (review S2, the coordinator's choice): with one store for every site, what sites
        // embed would follow the person from one to another. A sign-in through a provider is a
        // redirect of the page itself, and keeps its cookies.
        cookies.setAcceptThirdPartyCookies(page, false);
        workers();
        page.setBackgroundColor(site.background);
        page.setWebViewClient(new Client());
        page.setWebChromeClient(new Chrome());
        page.setDownloadListener((url, agent, disposition, type, length) -> download(page, url, agent, disposition, type, length));
        page.setFindListener((at, count, done) -> {
            if (done)
                findCount.setText(count == 0 ? site.word("find_none") : (at + 1) + "/" + count);
        });
        return page;
    }

    /**
     * The service workers' own settings, which no web view's settings
     * reach ("not tied to the lifetime of any WebView"): no file and no
     * content access either (review S3). Once per process, once a web view
     * was made.
     */
    private static void workers()
    {
        if (workersSet)
            return;
        android.webkit.ServiceWorkerWebSettings workers = android.webkit.ServiceWorkerController.getInstance().getServiceWorkerWebSettings();
        workers.setAllowFileAccess(false);
        workers.setAllowContentAccess(false);
        workersSet = true;
    }

    /** Where each page goes, the host shown, a drawing process that ends. */
    private final class Client extends WebViewClient
    {
        @Override
        public boolean shouldOverrideUrlLoading(WebView page, WebResourceRequest request)
        {
            String url = request.getUrl().toString();
            boolean inPopup = page == popup && popup != null;
            String current = inPopup ? popupCommitted : committed;
            SiteWeb.Window window = !inPopup ? SiteWeb.Window.SITE : popupTab ? SiteWeb.Window.TAB : SiteWeb.Window.POPUP;
            SiteWeb.Way way = SiteWeb.where(url, request.isForMainFrame(), request.hasGesture(), request.isRedirect(), current, committed, site.domain, window);
            switch (way) {
            case LOAD:
                return false;
            case BROWSER:
                browse(url);
                break;
            case OTHER_APP:
                hand(url);
                break;
            default:
                // Said once a page: a page that keeps asking fills no queue of toasts (review N5).
                if (request.isForMainFrame() && !current.equals(toldRefused)) {
                    toldRefused = current;
                    say(site.word(SiteWeb.refusedWord(url)));
                }
                break;
            }
            // A window whose first page went elsewhere goes, never a blank page over the site.
            if (inPopup && request.isForMainFrame() && SiteWeb.isEmptyWindow(popupCommitted))
                closeEmpty(page);
            return true;
        }

        // A request sent with a form's body (POST), remembered a while by its address: a file it
        // answered cannot be asked for again (SiteDownload). Nothing else is read; nothing is answered.
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView page, WebResourceRequest request)
        {
            if ("POST".equalsIgnoreCase(request.getMethod()))
                SiteWeb.posted(String.valueOf(request.getUrl()), System.currentTimeMillis());
            return null;
        }

        // A sign-in of the server's own (HTTP authentication): refused, as the web view's
        // default does, and said once for the page (review S4).
        @Override
        public void onReceivedHttpAuthRequest(WebView page, android.webkit.HttpAuthHandler handler, String host, String realm)
        {
            handler.cancel();
            String on = page == popup ? popupCommitted : committed;
            if (!on.equals(toldHttpAuth)) {
                toldHttpAuth = on;
                fetchSaid(site.word("http_auth"), true);
            }
        }

        // The page committed, its own or a same-document change: its address is the one shown,
        // and the one a fill is asked for. Written here alone (review of 22 November 2026,
        // finding 1): onPageCommitVisible comes later and may name an older navigation.
        @Override
        public void doUpdateVisitedHistory(WebView page, String url, boolean reload)
        {
            committed(page, url);
        }

        // The page's body now drawn: the bar drawn again, its address left as committed.
        @Override
        public void onPageCommitVisible(WebView page, String url)
        {
            shownHost();
        }

        // A new page in the site's view: its refusals counted afresh (SiteWeb.Refusals).
        @Override
        public void onPageStarted(WebView page, String url, android.graphics.Bitmap icon)
        {
            if (page == view)
                refusals.start();
        }

        // An answer of 400 or more, the page's or one of its own requests': a site its protection
        // service refuses is said once a page, in a computer's words, the browser offered
        // (docs/sites.md, "A site that refuses the view"). Only the status and the service's name
        // are read; nothing of the request is kept or logged.
        @Override
        public void onReceivedHttpError(WebView page, WebResourceRequest request, WebResourceResponse response)
        {
            if (page != view || request == null || response == null)
                return;
            int status = response.getStatusCode();
            if (refusals.heard(request.isForMainFrame(), status, android.os.SystemClock.elapsedRealtime()))
                fetchSaid(SiteWeb.refusedLine(site, status, SiteWeb.serviceOf(response.getResponseHeaders())), true);
        }

        @Override
        public boolean onRenderProcessGone(WebView page, RenderProcessGoneDetail detail)
        {
            // Its drawing process ended (the page's fault, or Android took its memory back):
            // the web views of this screen cannot be used again; the screen goes, Sioul stays.
            end();
            return true;
        }
    }

    private void committed(WebView page, String url)
    {
        if (page == view)
            committed = url == null ? "" : url;
        else if (page == popup && popup != null)
            popupCommitted = url == null ? "" : url;
        shownHost();
    }

    /** What a page asks of the screen: permissions, files, windows; its console is never logged. */
    private final class Chrome extends WebChromeClient
    {
        @Override
        public void onPermissionRequest(PermissionRequest request)
        {
            for (String resource : request.getResources()) {
                if (PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(resource))
                    askedCamera = true;
                else if (PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(resource))
                    askedMicrophone = true;
                else if (PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID.equals(resource))
                    askedMedia = true;
            }
            // Refused in this phase: the next asks you, site by site.
            request.deny();
        }

        @Override
        public void onGeolocationPermissionsShowPrompt(String origin, GeolocationPermissions.Callback callback)
        {
            askedLocation = true;
            callback.invoke(origin, false, false);
        }

        @Override
        public boolean onShowFileChooser(WebView page, ValueCallback<Uri[]> callback, FileChooserParams params)
        {
            if (files != null)
                files.onReceiveValue(null);
            files = null;
            // A file to save or a folder (a recent web view's other modes): not answered.
            if (!SiteWeb.choosesFiles(params.getMode())) {
                callback.onReceiveValue(null);
                return true;
            }
            files = callback;
            // Android's chooser for the field's types, extensions (".pdf") taken as their types (review F5).
            String[] types = SiteWeb.acceptTypes(params.getAcceptTypes(), extension -> android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension));
            Intent pick = new Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE);
            pick.setType(types.length == 1 ? types[0] : "*" + '/' + "*");
            if (types.length > 1)
                pick.putExtra(Intent.EXTRA_MIME_TYPES, types);
            if (params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE)
                pick.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            // Each request its own code: a late answer to an earlier one never reaches this one.
            filesAsked = FILES + (filesAsked - FILES + 1) % FILES_SPAN;
            try {
                startActivityForResult(pick, filesAsked);
            } catch (ActivityNotFoundException e) {
                files = null;
                callback.onReceiveValue(null);
                say(site.word("no_chooser"));
            }
            return true;
        }

        @Override
        public boolean onCreateWindow(WebView page, boolean dialog, boolean gesture, Message result)
        {
            // At a tap only, from the site's page, one at a time.
            if (!gesture || page != view || popup != null || ended)
                return false;
            try {
                popup = page();
            } catch (RuntimeException e) {
                return false;
            }
            // A new tab (no size asked) leaves for the browser when its first page is another site's (SiteWeb.where).
            popupTab = !dialog;
            popupCommitted = "";
            pages.addView(popup, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            ((WebView.WebViewTransport) result.obj).setWebView(popup);
            result.sendToTarget();
            shownHost();
            return true;
        }

        @Override
        public void onCloseWindow(WebView window)
        {
            if (window == popup)
                closePopup();
        }

        // A page's dialogs, Sioul's own (review N5): its host as their title, Close this site always
        // offered, and a second within a second of the last refused, so that no page holds the screen.
        @Override
        public boolean onJsAlert(WebView page, String url, String message, JsResult result)
        {
            return pageDialog(page, message, result, null, null, false);
        }

        @Override
        public boolean onJsConfirm(WebView page, String url, String message, JsResult result)
        {
            return pageDialog(page, message, result, null, null, true);
        }

        @Override
        public boolean onJsPrompt(WebView page, String url, String message, String defaultValue, JsPromptResult result)
        {
            return pageDialog(page, message, result, result, defaultValue, true);
        }

        @Override
        public boolean onJsBeforeUnload(WebView page, String url, String message, JsResult result)
        {
            // The page's own words are not shown, as browsers do: only whether to leave.
            return pageDialog(page, null, result, null, null, true);
        }

        @Override
        public boolean onConsoleMessage(ConsoleMessage message)
        {
            // A page's console never reaches Android's log.
            return true;
        }
    }

    /**
     * A window the page opened, still empty, goes once its navigation has
     * ended elsewhere: after the web view's call returns, never inside it.
     */
    private void closeEmpty(WebView window)
    {
        pages.post(() -> {
            if (window == popup && SiteWeb.isEmptyWindow(popupCommitted))
                closePopup();
        });
    }

    /**
     * A page's dialog (alert, confirm, prompt, or leaving with
     * {@code message} null): over the screen, its host as its title, OK
     * (and Cancel where the page asks), and Close this site, which always
     * gets the person out. One at a time; another within a second of the
     * last refused at once. The page's answer given exactly once.
     */
    private boolean pageDialog(WebView page, String message, JsResult result, JsPromptResult prompt, String given, boolean asks)
    {
        if (dialogShown || android.os.SystemClock.elapsedRealtime() - dialogGone < 1000 || isFinishing()) {
            result.cancel();
            return true;
        }
        dialogShown = true;
        boolean[] answered = { false };
        java.util.function.Consumer<Boolean> answer = yes -> {
            if (answered[0])
                return;
            answered[0] = true;
            if (!yes)
                result.cancel();
            else if (prompt != null)
                prompt.confirm(field(prompt) == null ? "" : field(prompt));
            else
                result.confirm();
        };
        EditText input = null;
        AlertDialog.Builder dialog = new AlertDialog.Builder(this);
        String host = SiteWeb.shownHost(page == popup ? popupCommitted : committed);
        if (message == null) {
            dialog.setTitle(site.word("leave_ask"));
            dialog.setPositiveButton(site.word("leave"), (d, w) -> answer.accept(true));
            dialog.setNegativeButton(site.word("stay"), (d, w) -> answer.accept(false));
        } else {
            dialog.setTitle(site.word("page_says").replace("{host}", host));
            dialog.setMessage(message.length() > 2000 ? message.substring(0, 2000) + "…" : message);
            if (prompt != null) {
                input = new EditText(this);
                input.setSingleLine(true);
                input.setText(given == null ? "" : given);
                FrameLayout room = new FrameLayout(this);
                room.setPadding(dp(24), 0, dp(24), 0);
                room.addView(input);
                dialog.setView(room);
                promptField = input;
            }
            dialog.setPositiveButton(site.word("ok"), (d, w) -> answer.accept(true));
            if (asks)
                dialog.setNegativeButton(site.word("cancel"), (d, w) -> answer.accept(false));
        }
        dialog.setNeutralButton(site.word("close_site"), (d, w) -> {
            answer.accept(false);
            finish();
        });
        dialog.setOnCancelListener(d -> answer.accept(false));
        AlertDialog shown = dialog.create();
        shown.setOnDismissListener(d -> {
            answer.accept(false);
            dialogShown = false;
            promptField = null;
            pageShown = null;
            dialogGone = android.os.SystemClock.elapsedRealtime();
        });
        pageShown = shown;
        shown.show();
        return true;
    }

    /** A page's dialog while it shows. */
    private AlertDialog pageShown;

    /** The prompt's field while its dialog shows. */
    private EditText promptField;

    /** What was typed in a prompt's field. */
    private String field(JsPromptResult prompt)
    {
        return promptField == null ? null : promptField.getText().toString();
    }

    /** The window the page opened goes; the site's page is in front again. */
    private void closePopup()
    {
        if (popup == null)
            return;
        WebView gone = popup;
        popup = null;
        popupCommitted = "";
        pages.removeView(gone);
        gone.destroy();
        shownHost();
    }

    /** The drawing process ended: every web view of the screen goes, then the screen; said once. */
    private void end()
    {
        if (ended)
            return;
        ended = true;
        for (WebView page : new WebView[] { popup, view }) {
            if (page != null) {
                pages.removeView(page);
                page.destroy();
            }
        }
        popup = null;
        view = null;
        if (!inFront) {
            // Behind another app (Android took its memory back): nothing said over that app; the
            // page loaded again when the screen comes back (review L2).
            Log.i(DoseAlarms.TAG, "Sites: a page's drawing process ended behind; loaded again at its return.");
            againAtReturn = true;
            return;
        }
        Log.i(DoseAlarms.TAG, "Sites: a page's drawing process ended; its screen closes.");
        say(site.word("ended"));
        finish();
    }

    /** The page made again after its drawing process ended behind: the kept page on the site's domain, else the site's own (review L2, L3). */
    private void again()
    {
        againAtReturn = false;
        try {
            view = page();
        } catch (RuntimeException e) {
            Log.w(DoseAlarms.TAG, "Sites: the page could not be made again: " + e.getClass().getSimpleName());
            browse(site.url);
            finish();
            return;
        }
        ended = false;
        pages.addView(view, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        String address = SiteWeb.again(committed, site.domain);
        committed = "";
        view.loadUrl(address != null ? address : site.url);
        shownHost();
        fetchSaid(site.word("loaded_again"), false);
    }

    /**
     * A download the page offered (review F3, F2, F4): never saved without
     * a question, even after a tap. The question names the file (its name
     * can be changed), its size when the site says it, the host it comes
     * from, a line of caution for a program, and where it goes (Downloads,
     * or a folder chosen in Android's own "Save as"); Cancel saves nothing.
     * One question at a time, three offers waiting at most: a page cannot
     * start several files unasked. Then Sioul fetches it itself, in the
     * site's session, for its host alone (SiteDownload). A file a form
     * made, or the page made itself ({@code blob:}, {@code data:}), cannot
     * be asked for again: said at once. A window opened only for it goes.
     */
    private void download(WebView page, String url, String agent, String disposition, String type, long length)
    {
        if (page == popup && popup != null && SiteWeb.isEmptyWindow(popupCommitted))
            closeEmpty(page);
        if (url == null || !SiteWeb.isHttps(url)) {
            if (url != null && (url.startsWith("blob:") || url.startsWith("data:")))
                fetchSaid(site.word("download_page"), true);
            else
                say(site.word("not_https"));
            return;
        }
        String name = SiteWeb.fileName(URLUtil.guessFileName(url, disposition, type));
        if (SiteWeb.wasPosted(url, System.currentTimeMillis())) {
            fetchFailed(name, SiteDownload.Why.FORM);
            return;
        }
        if (offers.size() >= OFFERS) {
            if (!toldTooMany)
                say(site.word("too_many"));
            toldTooMany = true;
            return;
        }
        offers.add(new SiteDownload.Offer(url, agent, type, length, name, SiteWeb.shownHost(url), SiteWeb.origin(committed)));
        askNext();
    }

    /** The next file offered, asked about once nothing else is asked, chosen or fetched. */
    private void askNext()
    {
        if (asking != null || choosing != null || fetching != null || offers.isEmpty() || isFinishing() || isDestroyed())
            return;
        ask(offers.poll());
        if (offers.isEmpty())
            toldTooMany = false;
    }

    /** The question for one file: what, from where, where to; Save or Cancel. */
    private void ask(SiteDownload.Offer offer)
    {
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setPadding(dp(24), dp(8), dp(24), 0);
        TextView from = new TextView(this);
        String size = offer.length > 0 ? SiteWeb.size(offer.length, getResources().getConfiguration().getLocales().get(0)) : "";
        from.setText((size.isEmpty() ? site.word("save_from") : site.word("save_size_from").replace("{size}", size)).replace("{host}", offer.host));
        from.setTextDirection(View.TEXT_DIRECTION_LOCALE);
        form.addView(from);
        EditText name = new EditText(this);
        name.setSingleLine(true);
        name.setHint(site.word("save_name"));
        name.setText(offer.name);
        int dot = offer.name.lastIndexOf('.');
        name.setSelection(0, dot > 0 ? dot : offer.name.length());
        form.addView(name);
        if (SiteDownload.isProgram(offer.name, offer.type)) {
            TextView caution = new TextView(this);
            caution.setText(site.word("save_program"));
            caution.setTypeface(Typeface.DEFAULT_BOLD);
            caution.setPadding(0, dp(8), 0, 0);
            form.addView(caution);
        }
        TextView where = new TextView(this);
        where.setText(site.word("save_where"));
        where.setPadding(0, dp(12), 0, 0);
        form.addView(where);
        // Each place Rust lists and this Java can save to, in that order; the first chosen.
        RadioGroup places = new RadioGroup(this);
        int[] ids = new int[site.places.size()];
        for (int i = 0; i < ids.length; i++) {
            RadioButton place = new RadioButton(this);
            ids[i] = View.generateViewId();
            place.setId(ids[i]);
            place.setText(site.word("place_" + site.places.get(i)));
            place.setMinHeight(dp(48));
            places.addView(place);
        }
        places.check(ids[0]);
        form.addView(places);
        ScrollView room = new ScrollView(this);
        room.addView(form);
        asking = new AlertDialog.Builder(this)
            .setTitle(site.word("save_title"))
            .setView(room)
            .setPositiveButton(site.word("save"), (dialog, which) -> {
                String place = SiteDownload.DOWNLOADS;
                for (int i = 0; i < ids.length; i++) {
                    if (ids[i] == places.getCheckedRadioButtonId())
                        place = site.places.get(i);
                }
                save(offer.named(SiteWeb.fileName(name.getText().toString())), place);
            })
            .setNegativeButton(site.word("cancel"), null)
            .create();
        asking.setOnDismissListener(dialog -> {
            asking = null;
            askNext();
        });
        asking.show();
    }

    /** A file said where it goes: fetched there, or "Save as" asked first. */
    private void save(SiteDownload.Offer offer, String place)
    {
        if (SiteDownload.CHOOSE.equals(place)) {
            Intent as = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType(SiteDownload.base(offer.type).isEmpty() ? "application/octet-stream" : SiteDownload.base(offer.type)).putExtra(Intent.EXTRA_TITLE, offer.name);
            try {
                choosing = offer;
                startActivityForResult(as, SAVE_AS);
            } catch (ActivityNotFoundException e) {
                choosing = null;
                say(site.word("no_app"));
            }
            return;
        }
        fetch(offer.job(SiteDownload.DOWNLOADS, null));
    }

    /** The file fetched, its line under the bar following it. */
    private void fetch(SiteDownload.Job job)
    {
        fetching = job;
        fetchSaid(site.word("saving").replace("{file}", job.name), false);
        fetchClose.setContentDescription(site.word("stop"));
        SiteDownload.fetch(getApplicationContext(), job, this::runOnUiThread, new SiteDownload.Heard() {
            @Override
            public void progress(long fetched, long length)
            {
                if (fetching == job && !isDestroyed())
                    fetchLine.setText(site.word("saving").replace("{file}", job.name) + " · " + SiteWeb.progress(fetched, length, getResources().getConfiguration().getLocales().get(0)));
            }

            @Override
            public void saved(Uri file, boolean own)
            {
                if (fetching == job)
                    fetching = null;
                if (isDestroyed())
                    return;
                String words = own ? site.word("saved_own") : SiteDownload.CHOOSE.equals(job.place) ? site.word("saved_choose") : site.word("saved").replace("{place}", site.word("place_downloads"));
                fetchSaid(words.replace("{file}", job.name), false);
                fetchClose.setContentDescription(site.word("close"));
                fetchAction.setText(site.word("open"));
                fetchAction.setVisibility(file != null ? View.VISIBLE : View.GONE);
                fetchAction.setOnClickListener(v -> openSaved(file, job.type));
                askNext();
            }

            @Override
            public void failed(SiteDownload.Why why)
            {
                if (fetching == job)
                    fetching = null;
                if (!isDestroyed()) {
                    fetchFailed(job.name, why);
                    askNext();
                }
            }
        });
    }

    /** The line under the bar: words, and Open in the browser when asked. */
    private void fetchSaid(String words, boolean browser)
    {
        fetchLine.setText(words);
        fetchRow.setVisibility(View.VISIBLE);
        fetchAction.setText(site.word("browser"));
        fetchAction.setVisibility(browser ? View.VISIBLE : View.GONE);
        fetchAction.setOnClickListener(v -> browse(shown()));
        fetchClose.setContentDescription(site.word("close"));
    }

    /** A file not saved: why, and the page in the browser where that helps. */
    private void fetchFailed(String name, SiteDownload.Why why)
    {
        if (why == SiteDownload.Why.CANCELLED) {
            fetchRow.setVisibility(View.GONE);
            return;
        }
        String reason = site.word("why_" + why.name().toLowerCase(java.util.Locale.ROOT));
        fetchSaid(site.word("save_failed").replace("{file}", name).replace("{why}", reason), SiteWeb.browserHelps(why));
    }

    /** Find's row's sibling: a file's progress, its end, or why it was not saved. */
    private View fetchRow()
    {
        fetchRow = new LinearLayout(this);
        fetchRow.setOrientation(LinearLayout.HORIZONTAL);
        fetchRow.setGravity(Gravity.CENTER_VERTICAL);
        fetchRow.setPadding(dp(12), dp(4), 0, dp(4));
        fetchRow.setVisibility(View.GONE);
        fetchLine = new TextView(this);
        fetchLine.setTextColor(site.text);
        fetchLine.setTextSize(14);
        fetchRow.addView(fetchLine, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        fetchAction = textButton("", site.word("open"), v -> {
        });
        fetchAction.setTextSize(15);
        fetchAction.setTypeface(Typeface.DEFAULT_BOLD);
        fetchAction.setPadding(dp(8), 0, dp(8), 0);
        fetchRow.addView(fetchAction);
        fetchClose = textButton("×", site.word("close"), v -> {
            SiteDownload.Job job = fetching;
            if (job != null)
                job.cancelled = true;
            fetchRow.setVisibility(View.GONE);
        });
        fetchRow.addView(fetchClose);
        return fetchRow;
    }

    /** A file saved, opened in the app for its type; said when none opens it. */
    private void openSaved(Uri file, String type)
    {
        String kind = SiteDownload.base(type);
        if (kind.isEmpty() || kind.equals("application/octet-stream")) {
            String known = getContentResolver().getType(file);
            kind = known == null || known.isEmpty() ? "application/octet-stream" : known;
        }
        Intent open = new Intent(Intent.ACTION_VIEW).setDataAndType(file, kind).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            startActivity(open);
        } catch (ActivityNotFoundException e) {
            say(site.word("no_app"));
        }
    }

    // ---------------------------------------------------------------- Android's calls

    /** Back: out of finding, then back in the page in front, then the pop-up closed, then the screen. */
    private void back()
    {
        if (finding.getVisibility() == View.VISIBLE) {
            closeFind();
            return;
        }
        WebView front = front();
        if (front != null && front.canGoBack()) {
            front.goBack();
            return;
        }
        if (popup != null) {
            closePopup();
            return;
        }
        finish();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed()
    {
        back();
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event)
    {
        // A hardware keyboard's Ctrl+F finds in the page, as in a browser.
        if (code == KeyEvent.KEYCODE_F && event.isCtrlPressed() && view != null) {
            openFind();
            return true;
        }
        return super.onKeyDown(code, event);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data)
    {
        if (request == SAVE_AS) {
            // Where the person chose to save the file: fetched there; nothing saved when left.
            SiteDownload.Offer offer = choosing;
            choosing = null;
            if (offer != null && result == RESULT_OK && data != null && data.getData() != null)
                fetch(offer.job(SiteDownload.CHOOSE, data.getData()));
            askNext();
            return;
        }
        if (request >= FILES && request < FILES + FILES_SPAN) {
            // Only the answer to the request waiting, checked before the page has it (review F1).
            if (request == filesAsked && files != null) {
                files.onReceiveValue(SiteWeb.chosen(result == RESULT_OK, data, getPackageName()));
                files = null;
            }
            return;
        }
        super.onActivityResult(request, result, data);
    }

    @Override
    protected void onPause()
    {
        // What the sites keep, written now: Android may end the process while it is away.
        inFront = false;
        flushCookies();
        for (WebView page : new WebView[] { view, popup }) {
            if (page != null)
                page.onPause();
        }
        super.onPause();
    }

    @Override
    protected void onResume()
    {
        super.onResume();
        inFront = true;
        underWindow = false;
        // Back from the window that answered a fill: its answer taken now.
        if (fillPage != null)
            takeFill();
        if (againAtReturn) {
            again();
            return;
        }
        for (WebView page : new WebView[] { view, popup }) {
            if (page != null)
                page.onResume();
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle out)
    {
        super.onSaveInstanceState(out);
        String kept = SiteWeb.kept(committed);
        if (kept != null)
            out.putString(SHOWN, kept);
    }

    @Override
    protected void onDestroy()
    {
        // A file under way stops with its site: nothing half-written stays (SiteDownload).
        if (fetching != null)
            fetching.cancelled = true;
        offers.clear();
        if (asking != null)
            asking.dismiss();
        if (pageShown != null)
            pageShown.dismiss();
        if (files != null) {
            files.onReceiveValue(null);
            files = null;
        }
        for (WebView page : new WebView[] { popup, view }) {
            if (page != null) {
                if (page.getParent() instanceof ViewGroup)
                    ((ViewGroup) page.getParent()).removeView(page);
                page.destroy();
            }
        }
        popup = null;
        view = null;
        // A fill under way goes with its screen: Rust drops its request, the window its card (finding 8).
        if (fillPage != null)
            forgetAsked(getApplicationContext());
        forgetFill();
        synchronized (SiteScreen.class) {
            if (alive.get() == this)
                alive = new java.lang.ref.WeakReference<>(null);
        }
        flushCookies();
        super.onDestroy();
    }

    /**
     * What the sites keep, written to the device: only once a web view was
     * made here, since asking the cookie manager loads the web view, which
     * throws again where it did not load (review L5); a failure is logged,
     * never thrown on Android's main thread.
     */
    private void flushCookies()
    {
        if (!madeView)
            return;
        try {
            CookieManager.getInstance().flush();
        } catch (RuntimeException e) {
            Log.w(DoseAlarms.TAG, "Sites: what the sites keep could not be written: " + e.getClass().getSimpleName());
        }
    }
}
