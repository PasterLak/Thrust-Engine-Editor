use super::super::print::block;
use super::*;

#[test]
fn a_script_is_read_and_printed_as_it_was() {
    let text = "local Door = part {
    speed = 2,
    [\"old name\"] = -1.5e3,
    names = { \"a\", 'b\\n\\65' },
}
local a, b <const> = ...
function Door:open(more, ...)
    if not (a and b) or self.x == 2 ^ -3 then
        (more or print)(\"x\" .. a .. b, #self.names - (1 - 2))
    elseif a // 2 > (b | 3) then
        return
    else
        for i = 1, 10, 2 do
            goto on
            ::on::
        end
    end
    repeat
        local f = function(x) return -x ^ 2, (-x) ^ 2 end
    until f(1) or (a or b) and ({ 1, [a] = 2; c = 3 }).c
    self.list[1], b = [[long
text]], nil
end";
    let own = read(text).unwrap();
    let shown = block(&own, 0);
    let again = read(&shown).unwrap();
    assert_eq!(block(&again, 0), shown);
    assert!(
        shown.contains("if not (a and b) or self.x == 2 ^ (-3) then"),
        "{shown}"
    );
    assert!(shown.contains("#self.names - (1 - 2)") && shown.contains("return -x ^ 2, (-x) ^ 2"));
    assert!(shown.contains("[\"old name\"] = -1.5e3") && shown.contains("\"b\\nA\""));
    assert!(shown.contains(";(more or print)(") && shown.contains("\"long\\ntext\", nil"));
    assert_eq!(read("a = 1\nb = = 2").unwrap_err().line, 2);
    assert_eq!(read("if a then\n\nb()").unwrap_err().line, 3);
}

#[test]
fn lines_stay_where_they_were() {
    let text = "local A = part {}\nfunction A:hop(n) -- note\n  self:jump_up(n)\n  wait(1)\n  error(\"six\")\nend\nA:when(\"start\", function(self)\n  while true do\n    -- a\n    self:hop(2)\n    if self.x > 3 then return end\n    wait()\n  end\nend)\nlast()";
    let woven = weave(text).unwrap();
    assert_eq!(woven.text.matches('\n').count(), text.matches('\n').count());
    let line = |number: usize| woven.text.lines().nth(number - 1).unwrap();
    assert!(
        line(3).contains("function(self, n) self:jump_up(n) end"),
        "{}",
        woven.text
    );
    assert!(line(5).contains("error(\"six\")") && line(15) == "last()");
    assert!(line(7).starts_with("A:when(\"start\", __flow(") && line(14).trim() == "}))");
    assert!(read(&woven.text).is_ok(), "{}", woven.text);
}

#[test]
fn what_cannot_be_kept_is_named() {
    let wrong = |body: &str| {
        let text = format!("local A = part {{}}\nA:when(\"start\", function(self)\n{body}\nend)");
        let found = weave(&text).unwrap_err();
        (found.line, found.text)
    };
    let (line, text) = wrong("local a = 1\nwait()\nprint(a)");
    assert!(line == 5 && text.contains("`a` is forgotten"), "{line} {text}");
    assert!(
        wrong("for k in pairs({}) do wait() end")
            .1
            .contains("cannot wait")
    );
    assert!(wrong("wait() return 5").1.contains("cannot give"));
    assert!(
        wrong("for i = 1, 3 do i = 2 wait() end")
            .1
            .contains("cannot be changed")
    );
    let hook = weave("local A = part {}\nfunction A:update() wait(1) end").unwrap_err();
    assert!(hook.text.contains("`update` cannot wait"));
    let shadow =
        "local A = part {}\nA:when(\"start\", function(self)\nlocal a = 1 wait() local a = 2 print(a) end)";
    assert!(weave(shadow).is_ok());
}
