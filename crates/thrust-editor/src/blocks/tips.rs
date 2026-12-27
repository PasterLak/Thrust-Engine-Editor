use thrust_play_build::blocks::{Form, Slot, Type};

pub fn of_form(form: Form) -> &'static str {
    match form {
        Form::Event => "tip.event",
        Form::Action => "tip.action",
        Form::End => "tip.end",
        Form::Wrap(_) => "tip.wrap",
        Form::Value(Type::Number) => "tip.number",
        Form::Value(Type::Flag) => "tip.flag",
        Form::Value(Type::Text | Type::List) => "tip.words",
    }
}

pub fn of_slot(slot: Slot) -> &'static str {
    match slot {
        Slot::Number(_) => "tip.slot.number",
        Slot::Text(_) => "tip.slot.words",
        Slot::Flag => "tip.slot.flag",
        Slot::Color(_) => "tip.slot.color",
        Slot::Message(_) => "tip.slot.message",
        Slot::Own(_) => "tip.slot.own",
        Slot::Inputs => "tip.slot.inputs",
        Slot::Input => "tip.slot.input",
        slot if slot.takes_blocks() => "tip.slot.name",
        _ => "tip.slot.list",
    }
}
