use std::rc::Rc;

use crate::graphics::{Area, Color, Renderer};
use crate::input::Target;
use crate::state::State as Store;
use crate::{Align, Justify, Key, Parent, Rectangle, Row, Size, Text, Widget};

use super::Column;

/// what a menu tells the app, from a click or a key
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEvent {
    /// an item was chosen, by its index in the menu that holds it
    Select(usize),

    /// escape was pressed with no submenu left to close
    Dismiss,
}

/// one row of a menu: a label, an optional hint, and what choosing it does.
pub struct MenuItem {
    label: String,
    shortcut: Option<String>,
    enabled: bool,
    separator: bool,
    on_select: Option<Rc<dyn Fn()>>,

    // the menu this item opens, drawn beside it
    submenu: Option<Box<Menu>>,
}

impl MenuItem {
    /// a row with this label, enabled, doing nothing yet.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            enabled: true,
            separator: false,
            on_select: None,
            submenu: None,
        }
    }

    /// a line between groups of items, which takes no selection and no clicks
    pub fn separator() -> Self {
        Self {
            label: String::new(),
            shortcut: None,
            enabled: false,
            separator: true,
            on_select: None,
            submenu: None,
        }
    }

    /// the key hint shown at the right, like "Ctrl+Q"
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());

        self
    }

    /// shown faded, skipped by the keyboard and not clickable
    pub fn disabled(mut self) -> Self {
        self.enabled = false;

        self
    }

    /// runs when the item is chosen, by a click or by enter
    pub fn on_select(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));

        self
    }

    /**
     * a menu opened from this item, shown to its right and reached with the
     * right arrow, or by pointing at the item. the menu's own id is not used:
     * the whole tree shares the id of the menu it hangs from.
     */
    pub fn submenu(mut self, menu: Menu) -> Self {
        self.submenu = Some(Box::new(menu));

        self
    }
}

/// a list of rows that can be navigated with the keyboard, opened and nested.
pub struct Menu {
    id: String,

    items: Vec<MenuItem>,

    width: Size,
    item_height: f32,
    padding: f32,
    gap: f32,
    font_size: f32,

    fill: Color,
    hover_fill: Color,
    pressed_fill: Color,
    text_color: Color,
    disabled_color: Color,
    shortcut_color: Color,
    separator_color: Color,

    on_event: Option<Rc<dyn Fn(MenuEvent)>>,
}

// one menu of the tree, as the last drawn frame built it
struct Level {
    // per item: whether the keyboard can land on it
    selectable: Vec<bool>,
    actions: Vec<Option<Rc<dyn Fn()>>>,

    // per item: the level its submenu is, none for a plain item
    children: Vec<Option<usize>>,

    // per item: where its row starts inside the panel
    offsets: Vec<f32>,

    // the height of the panel, rows and padding together
    height: f32,
}

#[derive(Default)]
struct State {
    levels: Vec<Level>,

    // the selected item at each open level; one entry means no submenu is open
    path: Vec<usize>,

    event: Option<Rc<dyn Fn(MenuEvent)>>,
}

impl State {
    /*
     * the level a depth of the open path points at. levels are registered in
     * depth-first order, so sibling submenus are not next to each other in
     * the list; walking the path through each level's children finds the
     * right one.
     */
    fn level_at(&self, depth: usize) -> Option<usize> {
        if self.levels.is_empty() {
            return None;
        }

        let mut level = 0;

        for d in 0..depth {
            let index = *self.path.get(d)?;
            let current = self.levels.get(level)?;

            level = current.children.get(index).copied().flatten()?;
        }

        (level < self.levels.len()).then_some(level)
    }

    fn level(&self, depth: usize) -> Option<&Level> {
        self.levels.get(self.level_at(depth)?)
    }

    // keeps the selection on an item the keyboard can reach, and drops levels that are gone
    fn normalize(&mut self) {
        self.path.truncate(self.levels.len().max(1));

        if self.path.is_empty() {
            self.path.push(0);
        }

        let mut depth = 0;

        while depth < self.path.len() {
            let Some(level) = self.level_at(depth) else {
                self.path.truncate(depth);
                break;
            };

            let level = &self.levels[level];

            let selected = self.path[depth];

            if !level.selectable.get(selected).copied().unwrap_or(false) {
                self.path[depth] = level
                    .selectable
                    .iter()
                    .position(|selectable| *selectable)
                    .unwrap_or(0);
            }

            let selected = self.path[depth];

            if level.children.get(selected).copied().flatten().is_none() {
                self.path.truncate(depth + 1);
                break;
            }

            depth += 1;
        }

        if self.path.is_empty() {
            self.path.push(0);
        }
    }

    // the submenu the selection at the last open level opens, if any
    fn open_child(&self) -> Option<usize> {
        let depth = self.path.len().checked_sub(1)?;

        let level = self.level(depth)?;

        level.children.get(self.path[depth]).copied().flatten()
    }
}

impl Menu {
    /// an empty menu kept under this name, which finds its state again every frame.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),

            items: Vec::new(),

            width: Size::Fixed(220.0),
            item_height: 32.0,
            padding: 6.0,
            gap: 2.0,
            font_size: 15.0,

            fill: Color::from("#1e1e2eee"),
            hover_fill: Color::from("#ffffff1a"),
            pressed_fill: Color::from("#ffffff30"),
            text_color: Color::from("#cdd6f4"),
            disabled_color: Color::from("#6c7086"),
            shortcut_color: Color::from("#9399b2"),
            separator_color: Color::from("#ffffff1f"),

            on_event: None,
        }
    }

    /// how wide it is, as big as its space by default.
    pub fn width(mut self, width: impl Into<Size>) -> Self {
        self.width = width.into();

        self
    }

    /// one more row at the end.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.items.push(item);

        self
    }

    /// how tall each row is.
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = height;

        self
    }

    /// space between the edge and the first item
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;

        self
    }

    /// the space between rows.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;

        self
    }

    /// the size of the labels, the hints are two smaller.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;

        self
    }

    /// the color of the menu itself, behind the rows.
    pub fn fill(mut self, fill: impl Into<Color>) -> Self {
        self.fill = fill.into();

        self
    }

    /// the color of the row under the pointer, or the one the keyboard is on.
    pub fn hover_fill(mut self, fill: impl Into<Color>) -> Self {
        self.hover_fill = fill.into();

        self
    }

    /// the color of a row while it is held down.
    pub fn pressed_fill(mut self, fill: impl Into<Color>) -> Self {
        self.pressed_fill = fill.into();

        self
    }

    /// the color of the labels.
    pub fn text_color(mut self, color: impl Into<Color>) -> Self {
        self.text_color = color.into();

        self
    }

    /// the color of a disabled row's label.
    pub fn disabled_color(mut self, color: impl Into<Color>) -> Self {
        self.disabled_color = color.into();

        self
    }

    /// the color of the hints and the arrow of a submenu.
    pub fn shortcut_color(mut self, color: impl Into<Color>) -> Self {
        self.shortcut_color = color.into();

        self
    }

    /// the color of the line a separator draws.
    pub fn separator_color(mut self, color: impl Into<Color>) -> Self {
        self.separator_color = color.into();

        self
    }

    /// every event the menu sends, from clicks and from keys
    pub fn on_event(mut self, handler: impl Fn(MenuEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(handler));

        self
    }

    /// the item the keyboard is on, in the deepest open menu
    pub fn selected(id: &str) -> Option<usize> {
        Store::find(id, |state: &State| state.path.last().copied()).flatten()
    }

    /// the items open from the top down, like [2, 1] for the second item of the third item's submenu
    pub fn path(id: &str) -> Option<Vec<usize>> {
        Store::find(id, |state: &State| state.path.clone())
    }

    /// forgets the selection, so a menu that opens again starts from the first item
    pub fn reset(id: &str) {
        Store::clear::<State>(id);
    }

    /*
     * gives a key to the menu: up and down move the selection, right opens a
     * submenu and left closes one, enter chooses and escape closes the deepest
     * menu, or dismisses the whole thing from the first one. returns whether
     * the menu used the key, so the app can pass the rest on.
     */
    /// gives a key to the menu, see the method's own docs below.
    pub fn key(id: &str, key: Key) -> bool {
        match key {
            Key::Down => {
                move_selection(id, 1);

                true
            }

            Key::Up => {
                move_selection(id, -1);

                true
            }

            Key::Right => open_child(id),

            Key::Left => close_child(id),

            Key::Enter | Key::Space => choose(id),

            Key::Escape => {
                if close_child(id) {
                    return true;
                }

                dismiss(id);

                true
            }

            _ => false,
        }
    }

    // builds a level for this menu and every submenu under it, in order of depth
    fn register(&self, levels: &mut Vec<Level>) -> usize {
        let level = levels.len();

        let mut registering = Level {
            selectable: Vec::new(),
            actions: Vec::new(),
            children: Vec::new(),
            offsets: Vec::new(),
            height: 0.0,
        };

        // where the next row starts, from the top of the panel
        let mut y = self.padding;

        for (index, item) in self.items.iter().enumerate() {
            let height = if item.separator {
                9.0
            } else {
                self.item_height
            };

            if index > 0 {
                y += self.gap;
            }

            registering.offsets.push(y);

            y += height;

            registering.selectable.push(!item.separator && item.enabled);

            registering.actions.push(item.on_select.clone());

            registering.children.push(None);
        }

        registering.height = y + self.padding;

        levels.push(registering);

        // the submenus come after, so a level's children are always deeper
        for (index, item) in self.items.iter().enumerate() {
            let Some(submenu) = &item.submenu else {
                continue;
            };

            let child = submenu.register(levels);

            levels[level].children[index] = Some(child);
        }

        level
    }

    // registers the whole tree and keeps the selection on something real
    fn sync(&self) {
        let mut levels = Vec::new();

        self.register(&mut levels);

        Store::with(&self.id, State::default, |state| {
            state.levels = levels;
            state.event = self.on_event.clone();

            state.normalize();
        });
    }

    // the menu at each open level, from the root down, with its level number
    fn open(&self) -> Vec<(&Menu, usize)> {
        let path = Menu::path(&self.id).unwrap_or_default();

        let mut open: Vec<(&Menu, usize)> = Vec::new();

        let mut menu = self;

        for (depth, index) in path.iter().enumerate() {
            open.push((menu, depth));

            let Some(item) = menu.items.get(*index) else {
                break;
            };

            let Some(submenu) = &item.submenu else {
                break;
            };

            menu = submenu;
        }

        open
    }

    // where each open menu sits: beside the item that opened it
    fn panels(&self, area: Area) -> Vec<(Area, &Menu, usize)> {
        let state = Store::find(&self.id, |state: &State| {
            (
                state.path.clone(),
                state
                    .levels
                    .iter()
                    .map(|level| (level.offsets.clone(), level.height, level.children.clone()))
                    .collect::<Vec<_>>(),
            )
        });

        let Some((path, levels)) = state else {
            return vec![(area, self, 0)];
        };

        let mut panels = Vec::new();

        let mut x = area.x;
        let mut y = area.y;

        let mut level_index = 0;

        for (menu, depth) in self.open() {
            let width = menu.width.resolve(area.width);

            let info = levels.get(level_index);

            let height = info.map_or(0.0, |(_, height, _)| *height);

            panels.push((Area::new(x, y, width, height), menu, depth));

            // the next menu starts beside the row that opened it
            let offset = info
                .and_then(|(offsets, _, _)| offsets.get(path[depth]).copied())
                .unwrap_or(0.0);

            let child = info
                .and_then(|(_, _, children)| children.get(path[depth]).copied().flatten())
                .unwrap_or(level_index);

            x += width + 2.0;
            y += offset;

            level_index = child;
        }

        panels
    }

    fn row(&self, root: &str, level: usize, index: usize, item: &MenuItem) -> Rectangle {
        if item.separator {
            return Rectangle::new()
                .width(Parent)
                .height(9.0)
                .align_child(Align::Center, Align::Center)
                .child(
                    Rectangle::new()
                        .width(Parent)
                        .height(1.0)
                        .fill(self.separator_color),
                );
        }

        let selected = Menu::path(root).is_some_and(|path| path.get(level) == Some(&index));

        let fill = if selected {
            self.hover_fill
        } else {
            Color::TRANSPARENT
        };

        let id = format!("{root}:{level}:{index}");

        let label_color = if item.enabled {
            self.text_color
        } else {
            self.disabled_color
        };

        // a long label gives way to the shortcut instead of running off the menu
        let mut content: Vec<Box<dyn Widget>> = vec![Box::new(
            Text::new(&item.label)
                .size(self.font_size)
                .color(label_color)
                .elide(),
        )];

        let hint = match (&item.shortcut, &item.submenu) {
            (Some(shortcut), _) => Some(shortcut.clone()),

            // a submenu says which way it opens
            (None, Some(_)) => Some(String::from("›")),

            (None, None) => None,
        };

        if let Some(hint) = hint {
            content.push(Box::new(
                Text::new(hint)
                    .size(self.font_size - 2.0)
                    .color(self.shortcut_color),
            ));
        }

        let mut row = Rectangle::new()
            .width(Parent)
            .height(self.item_height)
            .radius(6.0)
            .fill(fill)
            .padding(10.0)
            .align_child(Align::Start, Align::Center)
            .child(
                Row::new(content)
                    .width(Parent)
                    .justify(Justify::SpaceBetween)
                    .align(Align::Center),
            );

        if !item.enabled {
            return row;
        }

        let hover_id = String::from(root);
        let click_id = String::from(root);

        row = row
            .id(id)
            .hover_fill(self.hover_fill)
            .pressed_fill(self.pressed_fill)
            .on_hover(move |inside| {
                if inside {
                    select(&hover_id, level, index);
                }
            })
            .on_click(move |_| click(&click_id, level, index));

        row
    }

    fn rows(&self, menu: &Menu, level: usize) -> Column {
        let rows: Vec<Box<dyn Widget>> = menu
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                Box::new(menu.row(&self.id, level, index, item)) as Box<dyn Widget>
            })
            .collect();

        Column::new(rows).gap(menu.gap)
    }

    // everything the rows take, without the padding
    fn content_height(&self) -> f32 {
        let mut height = 0.0;

        for item in &self.items {
            height += if item.separator {
                9.0
            } else {
                self.item_height
            };
        }

        if self.items.len() > 1 {
            height += self.gap * (self.items.len() - 1) as f32;
        }

        height
    }

    fn inside(&self, area: Area) -> Area {
        Area::new(
            area.x + self.padding,
            area.y + self.padding,
            f32::max(area.width - self.padding * 2.0, 0.0),
            f32::max(area.height - self.padding * 2.0, 0.0),
        )
    }
}

impl Widget for Menu {
    fn width(&self) -> Size {
        self.width
    }

    fn height(&self) -> Size {
        Size::Fixed(self.content_height() + self.padding * 2.0)
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        self.sync();

        // the deepest menu last, so it sits on top of the one that opened it
        for (panel, menu, level) in self.panels(area) {
            renderer.rectangle(panel, menu.fill, 10.0.into());

            self.rows(menu, level).draw(renderer, menu.inside(panel));
        }
    }

    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        for (panel, menu, level) in self.panels(area) {
            self.rows(menu, level)
                .collect_targets(menu.inside(panel), targets);
        }
    }
}

fn select(id: &str, level: usize, index: usize) {
    let changed = Store::with(id, State::default, |state| {
        let Some(level_index) = state.level_at(level) else {
            return false;
        };

        let selectable = state
            .levels
            .get(level_index)
            .and_then(|level| level.selectable.get(index))
            .copied()
            .unwrap_or(false);

        if !selectable {
            return false;
        }

        let before = state.path.clone();

        // pointing at a menu closes the ones opened beside another item
        state.path.truncate(level);
        state.path.push(index);

        // an item with a submenu opens it right away, like the arrow key does
        let child = state
            .levels
            .get(level_index)
            .and_then(|level| level.children.get(index))
            .copied()
            .flatten();

        if let Some(child) = child {
            let first = state
                .levels
                .get(child)
                .and_then(|child| child.selectable.iter().position(|selectable| *selectable))
                .unwrap_or(0);

            state.path.push(first);
        }

        state.path != before
    });

    if changed {
        crate::changes::mark_all();
    }
}

fn move_selection(id: &str, step: isize) {
    Store::with(id, State::default, |state| {
        let Some(depth) = state.path.len().checked_sub(1) else {
            return;
        };

        let Some(level) = state.level(depth) else {
            return;
        };

        let count = level.selectable.len();

        if count == 0 {
            return;
        }

        let selectable = level.selectable.clone();

        let mut index = state.path[depth];

        for _ in 0..count {
            index = (index as isize + step).rem_euclid(count as isize) as usize;

            if selectable[index] {
                state.path[depth] = index;

                break;
            }
        }
    });

    crate::changes::mark_all();
}

// the right arrow: opens the submenu of the selected item, if it has one
fn open_child(id: &str) -> bool {
    let opened = Store::with(id, State::default, |state| {
        let Some(child) = state.open_child() else {
            return false;
        };

        let first = state
            .levels
            .get(child)
            .and_then(|child| child.selectable.iter().position(|selectable| *selectable))
            .unwrap_or(0);

        state.path.push(first);

        true
    });

    if opened {
        crate::changes::mark_all();
    }

    opened
}

// the left arrow: closes the deepest open submenu
fn close_child(id: &str) -> bool {
    let closed = Store::with(id, State::default, |state| {
        if state.path.len() < 2 {
            return false;
        }

        state.path.pop();

        true
    });

    if closed {
        crate::changes::mark_all();
    }

    closed
}

// enter: opens the selected submenu, or chooses the item
fn choose(id: &str) -> bool {
    if open_child(id) {
        return true;
    }

    let chosen = Store::find(id, |state: &State| {
        let depth = state.path.len().checked_sub(1)?;

        Some((depth, *state.path.get(depth)?))
    })
    .flatten();

    let Some((depth, index)) = chosen else {
        return false;
    };

    activate(id, depth, index);

    true
}

fn click(id: &str, level: usize, index: usize) {
    let has_child = Store::find(id, |state: &State| {
        let Some(level_index) = state.level_at(level) else {
            return false;
        };

        state
            .levels
            .get(level_index)
            .and_then(|level| level.children.get(index))
            .copied()
            .flatten()
            .is_some()
    })
    .unwrap_or(false);

    // clicking an item that opens a menu opens it, kept open by the path select sets
    select(id, level, index);

    if has_child {
        return;
    }

    activate(id, level, index);
}

fn activate(id: &str, level: usize, index: usize) {
    let (action, event) = Store::find(id, |state: &State| {
        let Some(level_index) = state.level_at(level) else {
            return (None, None);
        };

        let Some(items) = state.levels.get(level_index) else {
            return (None, None);
        };

        if !items.selectable.get(index).copied().unwrap_or(false) {
            return (None, None);
        }

        (
            items.actions.get(index).cloned().flatten(),
            state.event.clone(),
        )
    })
    .unwrap_or((None, None));

    if let Some(action) = action {
        action();
    }

    if let Some(event) = event {
        event(MenuEvent::Select(index));
    }

    crate::changes::mark_all();
}

fn dismiss(id: &str) {
    let event = Store::find(id, |state: &State| state.event.clone()).flatten();

    if let Some(event) = event {
        event(MenuEvent::Dismiss);
    }

    crate::changes::mark_all();
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::frame::build;
    use crate::scale::ScaleFactor;

    // the state is kept by drawing, the way a running menu fills it
    fn draw(menu: &Menu) {
        build(menu, 400, 400, 1.0, ScaleFactor::default());
    }

    fn nested(id: &str) -> Menu {
        Menu::new(id)
            .item(MenuItem::new("a"))
            .item(
                MenuItem::new("more").submenu(
                    Menu::new("ignored").item(MenuItem::new("b")).item(
                        MenuItem::new("deeper")
                            .submenu(Menu::new("also ignored").item(MenuItem::new("c"))),
                    ),
                ),
            )
            .item(MenuItem::new("z"))
    }

    #[test]
    fn a_menu_belongs_to_the_window_that_draws_it() {
        use crate::input::focus;

        let menu = nested("scoped");

        // drawn in one window, its keys are handled there
        focus::start_drawing(1);
        draw(&menu);

        Menu::key("scoped", Key::Down);
        assert_eq!(Menu::path("scoped"), Some(vec![1]));

        // the same name in another window is another menu
        focus::start_drawing(2);
        assert_eq!(Menu::path("scoped"), None);

        focus::start_drawing(0);
    }

    #[test]
    fn right_opens_a_submenu_and_left_closes_it() {
        let menu = nested("keys");

        draw(&menu);

        // the second item holds the submenu
        Menu::key("keys", Key::Down);

        assert_eq!(Menu::path("keys"), Some(vec![1]));

        assert!(Menu::key("keys", Key::Right));
        assert_eq!(Menu::path("keys"), Some(vec![1, 0]));

        // down and right again, one level deeper
        Menu::key("keys", Key::Down);
        assert_eq!(Menu::path("keys"), Some(vec![1, 1]));

        assert!(Menu::key("keys", Key::Right));
        assert_eq!(Menu::path("keys"), Some(vec![1, 1, 0]));

        // left closes one level at a time
        assert!(Menu::key("keys", Key::Left));
        assert_eq!(Menu::path("keys"), Some(vec![1, 1]));

        assert!(Menu::key("keys", Key::Left));
        assert_eq!(Menu::path("keys"), Some(vec![1]));
    }

    #[test]
    fn escape_closes_the_deepest_menu_then_dismisses() {
        let events = Rc::new(RefCell::new(Vec::new()));

        let menu = Menu::new("escape")
            .item(MenuItem::new("more").submenu(Menu::new("x").item(MenuItem::new("b"))))
            .on_event({
                let events = events.clone();

                move |event| events.borrow_mut().push(event)
            });

        draw(&menu);

        Menu::key("escape", Key::Right);

        assert_eq!(Menu::path("escape"), Some(vec![0, 0]));

        // the first escape only closes the submenu
        assert!(Menu::key("escape", Key::Escape));
        assert_eq!(Menu::path("escape"), Some(vec![0]));
        assert!(events.borrow().is_empty());

        // the next one dismisses the menu
        assert!(Menu::key("escape", Key::Escape));
        assert_eq!(*events.borrow(), vec![MenuEvent::Dismiss]);
    }

    #[test]
    fn pointing_at_an_item_opens_its_submenu_and_closes_the_last() {
        let menu = nested("hover");

        draw(&menu);

        // the pointer rests on the second item
        select("hover", 0, 1);
        assert_eq!(Menu::path("hover"), Some(vec![1, 0]));

        // and moves on to the third, which has none
        select("hover", 0, 2);
        assert_eq!(Menu::path("hover"), Some(vec![2]));

        // moving inside the submenu keeps the level above open
        select("hover", 0, 1);
        select("hover", 1, 0);
        assert_eq!(Menu::path("hover"), Some(vec![1, 0]));

        // and an item with a submenu opens it as it is pointed at
        select("hover", 1, 1);
        assert_eq!(Menu::path("hover"), Some(vec![1, 1, 0]));
    }

    #[test]
    fn enter_chooses_the_item_of_the_deepest_menu() {
        let chosen = Rc::new(RefCell::new(Vec::new()));

        let menu = Menu::new("enter")
            .item(
                MenuItem::new("more").submenu(Menu::new("x").item(MenuItem::new("b").on_select({
                    let chosen = chosen.clone();

                    move || chosen.borrow_mut().push("b")
                }))),
            )
            .item(MenuItem::new("never"));

        draw(&menu);

        // right opens the submenu, enter chooses b
        Menu::key("enter", Key::Right);
        Menu::key("enter", Key::Enter);

        assert_eq!(*chosen.borrow(), vec!["b"]);
    }

    #[test]
    fn sibling_submenus_keep_their_own_actions() {
        let picked = Rc::new(RefCell::new(Vec::new()));

        let action = |picked: &Rc<RefCell<Vec<&'static str>>>, name: &'static str| {
            let picked = picked.clone();

            move || picked.borrow_mut().push(name)
        };

        let first = Menu::new("ignored")
            .item(MenuItem::new("a0").on_select(action(&picked, "a0")))
            .item(MenuItem::new("a1").on_select(action(&picked, "a1")));

        let second = Menu::new("ignored")
            .item(MenuItem::new("b0").on_select(action(&picked, "b0")))
            .item(MenuItem::new("b1").on_select(action(&picked, "b1")));

        let menu = Menu::new("siblings")
            .item(MenuItem::new("first").submenu(first))
            .item(MenuItem::new("second").submenu(second));

        draw(&menu);

        // point at the second sibling, then pick its second item
        select("siblings", 0, 1);
        assert_eq!(Menu::path("siblings"), Some(vec![1, 0]));

        Menu::key("siblings", Key::Down);
        assert_eq!(Menu::path("siblings"), Some(vec![1, 1]));

        Menu::key("siblings", Key::Enter);
        assert_eq!(*picked.borrow(), vec!["b1"]);
    }

    #[test]
    fn sibling_submenu_panels_use_their_own_height() {
        let mut tall = Menu::new("ignored");

        for label in ["one", "two", "three", "four"] {
            tall = tall.item(MenuItem::new(label));
        }

        let short = Menu::new("ignored").item(MenuItem::new("only"));

        let menu = Menu::new("panels")
            .item(MenuItem::new("short").submenu(short))
            .item(MenuItem::new("tall").submenu(tall));

        draw(&menu);
        select("panels", 0, 1);

        let panels = menu.panels(Area::new(0.0, 0.0, 400.0, 400.0));

        assert_eq!(panels.len(), 2);
        assert_eq!(panels[0].0.height, 32.0 * 2.0 + 2.0 + 6.0 * 2.0);
        assert_eq!(panels[1].0.height, 32.0 * 4.0 + 2.0 * 3.0 + 6.0 * 2.0);
    }

    #[test]
    fn a_disabled_item_takes_no_selection() {
        let menu = Menu::new("disabled")
            .item(MenuItem::new("a"))
            .item(MenuItem::new("off").disabled())
            .item(MenuItem::new("c"));

        draw(&menu);

        // down goes from a straight to c, skipping off
        Menu::key("disabled", Key::Down);
        assert_eq!(Menu::selected("disabled"), Some(2));

        // and wraps back around to a
        Menu::key("disabled", Key::Down);
        assert_eq!(Menu::selected("disabled"), Some(0));
    }
}
