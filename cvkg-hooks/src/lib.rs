//! Lightweight lifecycle hooks.

type Callback = Box<dyn FnMut()>;

/// An ordered set of callbacks invoked by `run`.
#[derive(Default)]
pub struct Hook {
    callbacks: Vec<Callback>,
}

impl Hook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe<F: FnMut() + 'static>(&mut self, callback: F) {
        self.callbacks.push(Box::new(callback));
    }

    pub fn run(&mut self) {
        for callback in &mut self.callbacks {
            callback();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Hook;

    #[test]
    fn subscribers_run_in_subscription_order() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let mut hook = Hook::new();
        let order = Rc::new(RefCell::new(Vec::new()));
        let first = Rc::clone(&order);
        hook.subscribe(move || first.borrow_mut().push(1));
        let second = Rc::clone(&order);
        hook.subscribe(move || second.borrow_mut().push(2));
        hook.run();
        assert_eq!(*order.borrow(), vec![1, 2]);
    }

    #[test]
    fn empty_hook_is_a_no_op() {
        let mut hook = Hook::new();
        hook.run();
    }
}
