use thrust_ui::{Icon, Rect, Theme, Ui, with_alpha};

const MARK: f32 = 44.0;
const TEXT: f32 = 24.0;
const GAP: f32 = 8.0;

pub fn show(ui: &mut Ui, rect: Rect, icon: Icon, text: &str) {
    let tall = MARK + GAP + TEXT;
    let marked = rect.h >= tall;
    let mut place = rect.middle(rect.w.max(0.0), if marked { tall } else { TEXT });
    if marked {
        let center = place.take_top(MARK).center();
        ui.draw.dot(center, MARK * 0.5, with_alpha(Theme::text(), 12));
        ui.icon(icon, center, 20.0, Theme::faint());
        place.take_top(GAP);
    }
    ui.draw.label(place, text, Theme::SIZE, Theme::soft(), 0.5);
}
