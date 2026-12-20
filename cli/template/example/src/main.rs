mod bar;

use loki::*;

fn main() {
    App::new().window_per_monitor(bar::view).run();
}
