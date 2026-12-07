use openworks_core::{App, Icons};

pub(crate) const APP: App = App {
    path: "/site",
    name: "openworks Site",
    short_name: "Site",
    icons: Icons {
        small: include_bytes!("site-192.png"),
        large: include_bytes!("site-512.png"),
        maskable: include_bytes!("site-maskable.png"),
    },
    entry: "today",
};
