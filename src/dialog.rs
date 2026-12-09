//! The small GTK4 boundary. Load it only for interactive launches, so listing,
//! previews and automatic routes work without loading a graphical toolkit.
use std::{
    cell::Cell,
    collections::HashMap,
    ffi::{c_char, c_int, c_uint, c_void, CString},
    path::Path,
    sync::OnceLock,
};

use libloading::Library;

type Object = *mut c_void;
type Callback = unsafe extern "C" fn();
type DestroyNotify = unsafe extern "C" fn(Object, Object);

macro_rules! gtk_api {
    ($( $name:ident($($arg:ty),*) $(-> $ret:ty)?; )*) => {
        #[allow(clippy::type_complexity)]
        struct Gtk {
            $( $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?, )*
            _library: Library,
        }
        impl Gtk {
            fn load() -> Result<Self, String> {
                // The Linux GTK4 soname provides these public C ABI symbols.
                let library = unsafe { Library::new("libgtk-4.so.1") }
                    .map_err(|e| format!("GTK4 is required to show the chooser: {e}"))?;
                Ok(Self {
                    $( $name: *unsafe { library.get(concat!(stringify!($name), "\0").as_bytes()) }
                        .map_err(|e| format!("Could not load GTK4: {e}"))?, )*
                    _library: library,
                })
            }
        }
    };
}

fn gtk() -> Result<&'static Gtk, String> {
    // GTK keeps global state once initialized. Keep the library loaded until exit.
    static GTK: OnceLock<Result<Gtk, String>> = OnceLock::new();
    GTK.get_or_init(Gtk::load).as_ref().map_err(Clone::clone)
}

pub(crate) fn show_error(message: &str) {
    let (Ok(gtk), Ok(message)) = (gtk(), CString::new(message)) else {
        return;
    };
    // GtkAlertDialog is available from GTK 4.10. On older versions, stderr
    // remains the fallback rather than requiring an additional dialog program.
    unsafe {
        if (gtk.gtk_init_check)() == 0 {
            return;
        }
        let Ok(new) = gtk
            ._library
            .get::<unsafe extern "C" fn(*const c_char, ...) -> Object>(b"gtk_alert_dialog_new\0")
        else {
            return;
        };
        let Ok(choose) = gtk._library.get::<unsafe extern "C" fn(
            Object,
            Object,
            Object,
            unsafe extern "C" fn(Object, Object, Object),
            Object,
        )>(b"gtk_alert_dialog_choose\0") else {
            return;
        };
        let Ok(unref) = gtk
            ._library
            .get::<unsafe extern "C" fn(Object)>(b"g_object_unref\0")
        else {
            return;
        };
        unsafe extern "C" fn done(_: Object, _: Object, data: Object) {
            if let Ok(gtk) = self::gtk() {
                unsafe { (gtk.g_main_loop_quit)(data) }
            };
        }
        let event_loop = (gtk.g_main_loop_new)(std::ptr::null_mut(), 0);
        let alert = new(c"%s".as_ptr(), message.as_ptr());
        choose(
            alert,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            done,
            event_loop,
        );
        (gtk.g_main_loop_run)(event_loop);
        unref(alert);
        (gtk.g_main_loop_unref)(event_loop);
    }
}

gtk_api! {
    gtk_init_check() -> c_int;
    gtk_window_new() -> Object;
    gtk_window_set_title(Object, *const c_char);
    gtk_window_set_icon_name(Object, *const c_char);
    gtk_window_set_default_size(Object, c_int, c_int);
    gtk_window_set_child(Object, Object);
    gtk_window_present(Object);
    gtk_window_destroy(Object);
    gtk_box_new(c_int, c_int) -> Object;
    gtk_box_append(Object, Object);
    gtk_label_new(*const c_char) -> Object;
    gtk_label_set_xalign(Object, f32);
    gtk_label_set_wrap(Object, c_int);
    gtk_label_set_wrap_mode(Object, c_int);
    gtk_label_set_ellipsize(Object, c_int);
    gtk_image_new_from_icon_name(*const c_char) -> Object;
    gtk_image_new_from_gicon(Object) -> Object;
    gtk_icon_theme_get_for_display(Object) -> Object;
    gtk_icon_theme_has_icon(Object, *const c_char) -> c_int;
    g_desktop_app_info_new(*const c_char) -> Object;
    g_desktop_app_info_get_string(Object, *const c_char) -> *mut c_char;
    g_free(Object);
    g_file_new_for_path(*const c_char) -> Object;
    g_file_icon_new(Object) -> Object;
    gtk_image_set_pixel_size(Object, c_int);
    gtk_widget_add_css_class(Object, *const c_char);
    gtk_widget_set_size_request(Object, c_int, c_int);
    gtk_widget_set_hexpand(Object, c_int);
    gtk_widget_set_valign(Object, c_int);
    gtk_widget_set_tooltip_text(Object, *const c_char);
    gtk_widget_grab_focus(Object) -> c_int;
    gtk_widget_get_display(Object) -> Object;
    gtk_css_provider_new() -> Object;
    gtk_css_provider_load_from_data(Object, *const c_char, isize);
    gtk_style_context_add_provider_for_display(Object, Object, c_uint);
    gtk_style_context_remove_provider_for_display(Object, Object);
    g_object_unref(Object);
    gtk_list_box_set_activate_on_single_click(Object, c_int);
    gtk_list_box_set_show_separators(Object, c_int);
    gtk_list_box_new() -> Object;
    gtk_list_box_append(Object, Object);
    gtk_list_box_get_row_at_index(Object, c_int) -> Object;
    gtk_list_box_select_row(Object, Object);
    gtk_list_box_row_get_index(Object) -> c_int;
    gtk_scrolled_window_new() -> Object;
    gtk_scrolled_window_set_child(Object, Object);
    gtk_check_button_new_with_label(*const c_char) -> Object;
    gtk_check_button_get_active(Object) -> c_int;
    gtk_check_button_set_active(Object, c_int);
    gtk_button_new_with_label(*const c_char) -> Object;
    gtk_widget_set_margin_top(Object, c_int);
    gtk_widget_set_margin_bottom(Object, c_int);
    gtk_widget_set_margin_start(Object, c_int);
    gtk_widget_set_margin_end(Object, c_int);
    gtk_widget_set_vexpand(Object, c_int);
    gtk_widget_set_sensitive(Object, c_int);
    gtk_event_controller_key_new() -> Object;
    gtk_event_controller_set_propagation_phase(Object, c_int);
    gtk_widget_add_controller(Object, Object);
    g_main_loop_new(Object, c_int) -> Object;
    g_main_loop_run(Object);
    g_main_loop_quit(Object);
    g_main_loop_unref(Object);
    g_signal_connect_data(Object, *const c_char, Callback, Object, Option<DestroyNotify>, c_uint) -> std::ffi::c_ulong;
}

#[derive(Clone, Copy)]
pub(crate) struct Selection {
    pub(crate) index: usize,
    pub(crate) private: bool,
}

pub(crate) struct ProfileRow<'a> {
    pub(crate) index: usize,
    pub(crate) label: &'a str,
    pub(crate) executable: &'a str,
    pub(crate) icon: Option<&'a str>,
    pub(crate) supports_private: bool,
    pub(crate) suggested: bool,
}

struct State<'a> {
    gtk: &'a Gtk,
    event_loop: Object,
    list: Object,
    private: Object,
    rows: &'a [ProfileRow<'a>],
    selection: Cell<Option<Selection>>,
    active: Cell<bool>,
}

impl State<'_> {
    fn private(&self) -> bool {
        unsafe { (self.gtk.gtk_check_button_get_active)(self.private) != 0 }
    }

    fn activate(&self, position: usize) {
        let private = self.private();
        let Some(row) = self.rows.get(position) else {
            return;
        };
        if self.active.get() && (!private || row.supports_private) {
            self.selection.set(Some(Selection {
                index: row.index,
                private,
            }));
            self.active.set(false);
            unsafe { (self.gtk.g_main_loop_quit)(self.event_loop) };
        }
    }

    fn refresh(&self) {
        if !self.active.get() {
            return;
        }
        let private = self.private();
        // Keep shortcut numbers stable when private mode changes. Unsupported
        // profiles remain visible and cannot be activated by touch or keyboard.
        unsafe {
            for (i, profile) in self.rows.iter().enumerate() {
                let row = (self.gtk.gtk_list_box_get_row_at_index)(self.list, i as c_int);
                (self.gtk.gtk_widget_set_sensitive)(
                    row,
                    (!private || profile.supports_private).into(),
                );
            }
        }
    }
}

// Only deliberate activation commits. Focus, selection, and touch scrolling
// are left to GtkListBox and never launch a profile themselves.
unsafe extern "C" fn row_activated(_: Object, row: Object, data: Object) {
    let state = unsafe { &*data.cast::<State<'_>>() };
    let position = unsafe { (state.gtk.gtk_list_box_row_get_index)(row) };
    if let Ok(i) = usize::try_from(position) {
        state.activate(i);
    }
}
unsafe extern "C" fn toggled(_: Object, data: Object) {
    unsafe { &*data.cast::<State<'_>>() }.refresh();
}
unsafe extern "C" fn cancel(_: Object, data: Object) {
    let state = unsafe { &*data.cast::<State<'_>>() };
    unsafe { (state.gtk.g_main_loop_quit)(state.event_loop) };
}
unsafe extern "C" fn close(window: Object, data: Object) -> c_int {
    unsafe { cancel(window, data) };
    1 // The caller destroys the window after the loop returns.
}
#[derive(Debug, PartialEq)]
enum Shortcut {
    Cancel,
    TogglePrivate,
    Profile(usize),
}

fn shortcut(key: c_uint, modifiers: c_uint) -> Option<Shortcut> {
    // Match the produced digit, not its physical key: layouts such as AZERTY
    // need Shift for 1–9. Leave desktop and assistive shortcuts untouched.
    if modifiers & (4 | 8 | (1 << 26) | (1 << 27) | (1 << 28)) != 0 {
        return None;
    }
    match key {
        0xff1b => Some(Shortcut::Cancel),
        0x70 | 0x50 => Some(Shortcut::TogglePrivate),
        0x31..=0x39 => Some(Shortcut::Profile((key - 0x31) as usize)),
        0xffb1..=0xffb9 => Some(Shortcut::Profile((key - 0xffb1) as usize)),
        _ => None,
    }
}

unsafe extern "C" fn key(
    controller: Object,
    keyval: c_uint,
    _: c_uint,
    modifiers: c_uint,
    data: Object,
) -> c_int {
    let state = unsafe { &*data.cast::<State<'_>>() };
    match shortcut(keyval, modifiers) {
        Some(Shortcut::Cancel) => unsafe { cancel(controller, data) },
        Some(Shortcut::TogglePrivate) => unsafe {
            (state.gtk.gtk_check_button_set_active)(state.private, (!state.private()).into())
        },
        Some(Shortcut::Profile(i)) if i < state.rows.len() => state.activate(i),
        _ => return 0,
    }
    1
}

// Keep colors, focus rings, and selected states native to the desktop theme.
const STYLE: &str = "
.broutr-title { font-size: 1.35em; font-weight: bold; }
.broutr-profile { font-weight: bold; }
.broutr-key { border: 1px solid currentColor; border-radius: 6px; padding: 2px 6px; font-family: monospace; }
.broutr-caption { font-size: 0.9em; }
.broutr-list { border-radius: 8px; }
";

impl Gtk {
    fn desktop_icon(&self, id: &str) -> Option<String> {
        let id = CString::new(id).ok()?;
        unsafe {
            let app = (self.g_desktop_app_info_new)(id.as_ptr());
            if app.is_null() {
                return None;
            }
            let raw = (self.g_desktop_app_info_get_string)(app, c"Icon".as_ptr());
            (self.g_object_unref)(app);
            if raw.is_null() {
                return None;
            }
            let value = std::ffi::CStr::from_ptr(raw)
                .to_str()
                .ok()
                .map(str::to_owned);
            (self.g_free)(raw.cast());
            value
        }
    }

    fn browser_image(&self, icon: &crate::icons::Icon) -> Object {
        use crate::icons::Icon;
        unsafe {
            let image = match icon {
                Icon::Theme(name) => (self.gtk_image_new_from_icon_name)(
                    CString::new(name.as_str()).unwrap().as_ptr(),
                ),
                Icon::File(path) => {
                    let file =
                        (self.g_file_new_for_path)(CString::new(path.as_str()).unwrap().as_ptr());
                    let gicon = (self.g_file_icon_new)(file);
                    let image = (self.gtk_image_new_from_gicon)(gicon);
                    (self.g_object_unref)(gicon);
                    (self.g_object_unref)(file);
                    image
                }
            };
            (self.gtk_image_set_pixel_size)(image, 32);
            image
        }
    }

    fn label(&self, text: &std::ffi::CStr, class: &std::ffi::CStr) -> Object {
        unsafe {
            let label = (self.gtk_label_new)(text.as_ptr());
            (self.gtk_label_set_xalign)(label, 0.0);
            (self.gtk_widget_add_css_class)(label, class.as_ptr());
            label
        }
    }
}

pub(crate) fn choose(
    origin: &str,
    rows: &[ProfileRow<'_>],
    reason: Option<&str>,
    initially_private: bool,
) -> Result<Option<Selection>, String> {
    let gtk = gtk()?;
    let origin = CString::new(origin).map_err(|_| "Invalid link origin.")?;
    let reason = reason
        .map(CString::new)
        .transpose()
        .map_err(|_| "Invalid suggestion reason.")?;
    let first = rows.first().ok_or("No profiles to choose from.")?;
    let shortcuts = if rows.len() == 1 {
        "1 opens profile".into()
    } else {
        format!("1–{} open directly", rows.len().min(9))
    };
    let hint = CString::new(format!(
        "↑↓ to choose · Enter to open · {shortcuts} · P for private · Esc to cancel"
    ))
    .unwrap();
    // All widget types and signal signatures here match the GTK4 C API. GTK
    // takes ownership of widget children; destroy the window before dropping
    // the callback state.
    unsafe {
        if (gtk.gtk_init_check)() == 0 {
            return Err("GTK4 could not open the display.".into());
        }
        let window = (gtk.gtk_window_new)();
        (gtk.gtk_window_set_title)(window, c"broutr · Choose a browser profile".as_ptr());
        (gtk.gtk_window_set_icon_name)(window, c"broutr".as_ptr());
        (gtk.gtk_window_set_default_size)(window, 464, 230 + rows.len().min(6) as c_int * 60);
        let display = (gtk.gtk_widget_get_display)(window);
        let css = (gtk.gtk_css_provider_new)();
        (gtk.gtk_css_provider_load_from_data)(css, STYLE.as_ptr().cast(), STYLE.len() as isize);
        (gtk.gtk_style_context_add_provider_for_display)(display, css, 600);
        let content = (gtk.gtk_box_new)(1, 8);
        (gtk.gtk_widget_set_margin_top)(content, 16);
        (gtk.gtk_widget_set_margin_bottom)(content, 12);
        (gtk.gtk_widget_set_margin_start)(content, 16);
        (gtk.gtk_widget_set_margin_end)(content, 16);
        (gtk.gtk_window_set_child)(window, content);

        let header = (gtk.gtk_box_new)(0, 12);
        (gtk.gtk_box_append)(content, header);
        let cow = (gtk.gtk_image_new_from_icon_name)(c"broutr".as_ptr());
        (gtk.gtk_image_set_pixel_size)(cow, 44);
        (gtk.gtk_box_append)(header, cow);
        let titles = (gtk.gtk_box_new)(1, 2);
        (gtk.gtk_widget_set_hexpand)(titles, 1);
        (gtk.gtk_box_append)(header, titles);
        (gtk.gtk_box_append)(titles, gtk.label(c"Open link in…", c"broutr-title"));
        let origin = gtk.label(&origin, c"broutr-origin");
        (gtk.gtk_label_set_wrap)(origin, 1);
        (gtk.gtk_label_set_wrap_mode)(origin, 2); // PANGO_WRAP_WORD_CHAR
        (gtk.gtk_box_append)(titles, origin);
        let cancel_button = (gtk.gtk_button_new_with_label)(c"Cancel".as_ptr());
        (gtk.gtk_widget_set_size_request)(cancel_button, -1, 44);
        (gtk.gtk_widget_set_valign)(cancel_button, 3); // GTK_ALIGN_CENTER
        (gtk.gtk_box_append)(header, cancel_button);

        let private = (gtk.gtk_check_button_new_with_label)(c"Open in a private window".as_ptr());
        (gtk.gtk_widget_set_size_request)(private, -1, 44);
        (gtk.gtk_check_button_set_active)(private, initially_private.into());
        (gtk.gtk_box_append)(content, private);
        (gtk.gtk_box_append)(
            content,
            gtk.label(c"Tap a profile to open", c"broutr-profile"),
        );
        if let Some(reason) = reason {
            let label = gtk.label(&reason, c"broutr-caption");
            (gtk.gtk_label_set_wrap)(label, 1);
            (gtk.gtk_box_append)(content, label);
        }
        let scroll = (gtk.gtk_scrolled_window_new)();
        (gtk.gtk_widget_set_vexpand)(scroll, 1);
        (gtk.gtk_box_append)(content, scroll);
        let list = (gtk.gtk_list_box_new)();
        (gtk.gtk_widget_add_css_class)(list, c"broutr-list".as_ptr());
        (gtk.gtk_list_box_set_show_separators)(list, 1);
        (gtk.gtk_list_box_set_activate_on_single_click)(list, 1);
        (gtk.gtk_scrolled_window_set_child)(scroll, list);
        let theme = (gtk.gtk_icon_theme_get_for_display)(display);
        let mut icons = HashMap::new();
        for (i, row) in rows.iter().enumerate() {
            let item = (gtk.gtk_box_new)(0, 12);
            (gtk.gtk_widget_set_size_request)(item, -1, 54);
            (gtk.gtk_widget_set_margin_start)(item, 12);
            (gtk.gtk_widget_set_margin_end)(item, 12);
            let icon = icons.entry((row.executable, row.icon)).or_insert_with(|| {
                crate::icons::resolve(
                    Path::new(row.executable),
                    row.icon,
                    |id| gtk.desktop_icon(id),
                    |name| {
                        CString::new(name)
                            .is_ok_and(|s| (gtk.gtk_icon_theme_has_icon)(theme, s.as_ptr()) != 0)
                    },
                )
            });
            (gtk.gtk_box_append)(item, gtk.browser_image(icon));
            let names = (gtk.gtk_box_new)(1, 1);
            (gtk.gtk_widget_set_hexpand)(names, 1);
            (gtk.gtk_widget_set_valign)(names, 3);
            (gtk.gtk_box_append)(item, names);
            let (browser, profile) = row
                .label
                .split_once(" · ")
                .map_or((None, row.label), |(browser, profile)| {
                    (Some(browser), profile)
                });
            for (name, class) in [
                (Some(profile), c"broutr-profile"),
                (browser, c"broutr-caption"),
            ] {
                if let Some(name) = name {
                    let name = CString::new(name).expect("validated target label");
                    let label = gtk.label(&name, class);
                    (gtk.gtk_label_set_ellipsize)(label, 3); // PANGO_ELLIPSIZE_END
                    (gtk.gtk_box_append)(names, label);
                }
            }
            let flags = (gtk.gtk_box_new)(1, 2);
            (gtk.gtk_widget_set_valign)(flags, 3);
            if row.suggested {
                (gtk.gtk_box_append)(flags, gtk.label(c"Suggested", c"broutr-profile"));
            }
            if !row.supports_private {
                (gtk.gtk_box_append)(flags, gtk.label(c"Normal only", c"broutr-caption"));
            }
            (gtk.gtk_box_append)(item, flags);
            if i < 9 {
                let number = CString::new((i + 1).to_string()).unwrap();
                let badge = gtk.label(&number, c"broutr-key");
                (gtk.gtk_widget_set_valign)(badge, 3);
                (gtk.gtk_box_append)(item, badge);
            }
            (gtk.gtk_list_box_append)(list, item);
            let full = CString::new(row.label).expect("validated target label");
            (gtk.gtk_widget_set_tooltip_text)(item, full.as_ptr());
        }
        let first_row = (gtk.gtk_list_box_get_row_at_index)(list, 0);
        (gtk.gtk_list_box_select_row)(list, first_row);
        let footer = gtk.label(&hint, c"broutr-caption");
        (gtk.gtk_label_set_wrap)(footer, 1);
        (gtk.gtk_box_append)(content, footer);
        let controller = (gtk.gtk_event_controller_key_new)();
        (gtk.gtk_event_controller_set_propagation_phase)(controller, 1); // GTK_PHASE_CAPTURE
        (gtk.gtk_widget_add_controller)(window, controller);
        let state = Box::new(State {
            gtk,
            event_loop: (gtk.g_main_loop_new)(std::ptr::null_mut(), 0),
            list,
            private,
            rows,
            selection: Cell::new(None),
            active: Cell::new(true),
        });
        let data = std::ptr::from_ref(state.as_ref()).cast_mut().cast();
        macro_rules! connect {
            ($obj:expr, $signal:expr, $handler:ident, $ty:ty) => {
                (gtk.g_signal_connect_data)(
                    $obj,
                    $signal.as_ptr(),
                    std::mem::transmute::<$ty, Callback>($handler),
                    data,
                    None,
                    0,
                );
            };
        }
        connect!(
            list,
            c"row-activated",
            row_activated,
            unsafe extern "C" fn(Object, Object, Object)
        );
        connect!(
            private,
            c"toggled",
            toggled,
            unsafe extern "C" fn(Object, Object)
        );
        connect!(
            cancel_button,
            c"clicked",
            cancel,
            unsafe extern "C" fn(Object, Object)
        );
        connect!(
            window,
            c"close-request",
            close,
            unsafe extern "C" fn(Object, Object) -> c_int
        );
        connect!(
            controller,
            c"key-pressed",
            key,
            unsafe extern "C" fn(Object, c_uint, c_uint, c_uint, Object) -> c_int
        );
        state.refresh();
        (gtk.gtk_window_present)(window);
        if !initially_private || first.supports_private {
            (gtk.gtk_widget_grab_focus)(first_row);
        }
        (gtk.g_main_loop_run)(state.event_loop);
        state.active.set(false);
        (gtk.gtk_window_destroy)(window);
        (gtk.g_main_loop_unref)(state.event_loop);
        (gtk.gtk_style_context_remove_provider_for_display)(display, css);
        (gtk.g_object_unref)(css);
        Ok(state.selection.get())
    }
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;

    #[test]
    fn direct_choices_follow_the_visible_numbers_and_keyboard_layout() {
        for i in 0..9 {
            for key in [0x31 + i, 0xffb1 + i] {
                for modifiers in [0, 1, 2, 16] {
                    assert_eq!(
                        shortcut(key, modifiers),
                        Some(Shortcut::Profile(i as usize))
                    );
                }
            }
        }
        for key in [b'0' as u32, 0xff0d, 0xff52, 0xff54, 0xff09] {
            assert_eq!(shortcut(key, 0), None); // keep native focus/activation
        }
    }

    #[test]
    fn private_and_cancel_shortcuts_do_not_steal_desktop_combinations() {
        assert_eq!(shortcut(b'p' as u32, 0), Some(Shortcut::TogglePrivate));
        assert_eq!(shortcut(b'P' as u32, 2), Some(Shortcut::TogglePrivate));
        assert_eq!(shortcut(0xff1b, 0), Some(Shortcut::Cancel));
        for modifier in [4, 8, 1 << 26, 1 << 27, 1 << 28] {
            for key in [0x31, b'p' as u32, 0xff1b] {
                assert_eq!(shortcut(key, modifier), None);
            }
        }
    }
}
