use openworks_core::{App, Icons};

pub(crate) const APP: App = App {
    path: "/delivery",
    name: "openworks Delivery",
    short_name: "Delivery",
    icons: Icons {
        small: include_bytes!("delivery-192.png"),
        large: include_bytes!("delivery-512.png"),
        maskable: include_bytes!("delivery-maskable.png"),
    },
    entry: "today",
};
