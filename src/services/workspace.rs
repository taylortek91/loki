#[derive(Debug, Clone, PartialEq, Eq)]
/// one workspace of a compositor, as it was when read.
pub struct Workspace {
    pub(crate) id: i64,

    // position on its monitor, starting at 1
    pub(crate) index: u32,

    pub(crate) name: Option<String>,
    pub(crate) output: Option<String>,

    // shown on its monitor, even when another monitor has focus
    pub(crate) active: bool,

    pub(crate) focused: bool,
    pub(crate) urgent: bool,

    // how many windows are on it
    pub(crate) windows: u32,
}

impl Workspace {
    /// what the compositor calls it, which can be negative or not a number at all.
    pub fn id(&self) -> i64 {
        self.id
    }

    /// its number in the usual order.
    pub fn index(&self) -> u32 {
        self.index
    }

    /// the name it was given, none when it has only a number.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// the monitor it shows on, none when it shows nowhere.
    pub fn output(&self) -> Option<&str> {
        self.output.as_deref()
    }

    /// whether it is the one showing on its monitor.
    pub fn active(&self) -> bool {
        self.active
    }

    /// whether it is the one taking input.
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// whether a window on it asked for attention.
    pub fn urgent(&self) -> bool {
        self.urgent
    }

    /// 0 for an empty workspace, one that only shows the desktop
    pub fn windows(&self) -> u32 {
        self.windows
    }
}
