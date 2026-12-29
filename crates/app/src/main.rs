//! The public viewer: its list of plugins.

use hotwash_plugin_ace::Ace;
use hotwash_plugin_api::Plugin;
use hotwash_plugin_core::Core;

fn plugins() -> Vec<Box<dyn Plugin>> {
    vec![Box::new(Core), Box::new(Ace)]
}

fn main() -> Result<(), hotwash_view::RunError> {
    hotwash_view::run(plugins())
}
