use assets::image::decode_png_premultiplied;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

use crate::engine::assets::{AssetStore, Decoded};

pub const PLUGINS_ICON: &str = "plugins_icon";
pub const PLUGINS_BUTTON_ICON: &str = "plugins_button_icon";

pub const FITS_WHOLE: &str = "square_icon";

const PICTURES: [(&str, &[u8]); 2] = [
    (PLUGINS_ICON, include_bytes!("../../branding/plugins.png")),
    (PLUGINS_BUTTON_ICON, include_bytes!("../../branding/plugins_button.png")),
];

pub fn picture(asset: &str, rect: Rect) -> Node {
    let mut node = Node { kind: "static_bitmap".into(), rect, params: PARENT_CONTEXT, ..Node::default() };
    node.vars.insert(FITS_WHOLE.into(), "true".into());
    node.set_image(asset);
    node
}

pub fn adopt_pictures(assets: &mut AssetStore) {
    for (name, png) in PICTURES {
        match decode_png_premultiplied(png) {
            Ok(image) => assets.keep(name, Decoded::Image(image)),
            Err(e) => log::warn!("the picture {name} is not valid: {e}"),
        }
    }
}
