# Forms and validation

## Inputs

```rust
let name = Input::new("Your name");
let plan = Select::new("Choose a plan")
    .option("Free", 0usize)
    .option("Pro", 1usize)
    .on_change(|choice| println!("picked {choice}"));
```

Inputs are regular views: compose them in a `VStack` and read their state
through callbacks or a bound `Signal`.

## A validation-first form

`Form` aggregates fields and validates them together:

```rust
use cvkg_core::form_validation::ValidationRule;

let form = Form::new()
    .submit_label("Create account")
    .field(
        FormField::new("Email", Input::new("you@example.com"))
            .required()
            .rule(ValidationRule::Email),
    )
    .field(
        FormField::new("Password", Input::new("At least 8 characters"))
            .required()
            .rule(ValidationRule::MinLength(8)),
    )
    .on_submit(|| {
        // only runs when every field passes
    });
```

Rules are attached per field and evaluated in order; the first failing rule
produces the field's error. The `ValidationRule` variants are `Required`,
`MinLength`, `MaxLength`, `Email`, `Range`, `OneOf` and `Pattern`.

## Structured rules

The same rules can be written as an object, which is how generative-UI
programs declare them:

```text
Input("email", "Email", null, {required: true, email: true})
```

`cvkg-genui` parses and evaluates these rules (`validation_rules`), and maps
the overlapping ones to `cvkg_core::ValidationRule` / `ValidationSchema` at the
host boundary.

## Form state

`FormBinder<T>` holds a form's data, errors and rules; `FormBinding<T>` is a
getter/setter pair over any storage. Use a binder when the form's values must
be read elsewhere (a query argument, an action payload, a conditional):

```rust
let mut binder = FormBinder::new(MyFormState::default());
binder.add_rule("email", |state| {
    if state.email.contains('@') { Ok(()) } else { Err("invalid email".into()) }
});
let valid = binder.validate();
let email_error = binder.error_for("email");
```

## Multi-step forms

Compose forms inside a `NavigationStack` or a `Carousel`, keeping the binder
in a parent `Signal` so values survive step changes.

Next: [Theming and design tokens](theming.md).
