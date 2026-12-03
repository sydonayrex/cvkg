use cvkg::prelude::*;

#[derive(Clone)]
struct Counter {
    count: Signal<i32>,
}

impl Default for Counter {
    fn default() -> Self {
        Self {
            count: use_signal(|| 0),
        }
    }
}

impl View for Counter {
    type Body = VStack;
    fn body(self) -> Self::Body {
        let dec = self.count.clone();
        let inc = self.count.clone();
        let label = self.count.clone();
        VStack::new(12.0)
            .child(Text::new(format!("Count: {}", label.get())).font_size(28.0))
            .child(
                HStack::new(8.0)
                    .child(Button::new("-", move || dec.set(dec.get() - 1)))
                    .child(Button::new("+", move || inc.set(inc.get() + 1))),
            )
    }
}

fn main() {
    cvkg::native::NativeRenderer::run(Counter::default(), None);
}
