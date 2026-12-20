/// a screen the compositor shows windows on, handed to views made once per monitor
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// what the compositor calls it, like "DP-1".
    pub name: String,

    /// width in widget units, with the compositor and App scale factors already accounted for
    pub width: u32,
    /// height in widget units, with the compositor and App scale factors already accounted for
    pub height: u32,
}
