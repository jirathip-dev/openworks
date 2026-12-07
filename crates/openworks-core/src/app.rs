/// A phone app at a path of the host's domain: its names, its icons and the screen it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App {
    pub path: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub icons: Icons,
    pub entry: &'static str,
}

/// An app's icons as PNG files: 192 by 192, 512 by 512, and 512 by 512 drawn inside the maskable safe zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icons {
    pub small: &'static [u8],
    pub large: &'static [u8],
    pub maskable: &'static [u8],
}
