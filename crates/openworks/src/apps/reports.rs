use openworks_core::{App, Icons};

pub(crate) const APP: App = App {
    path: "/reports",
    name: "openworks Reports",
    short_name: "Reports",
    icons: Icons {
        small: include_bytes!("reports-192.png"),
        large: include_bytes!("reports-512.png"),
        maskable: include_bytes!("reports-maskable.png"),
    },
    entry: "reports",
};
