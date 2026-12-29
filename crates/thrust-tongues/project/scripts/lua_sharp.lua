local LuaSharp = part { high = 0, said = "", spot = vec(0, 0, 0), even = false, odd = true, turned = "" }

function LuaSharp:start()
    local own = common("OwnSharp")
    self.high = own.push_up(self, 2.5)
    self.said = own.greet(self, "Ada", 2, true)
    self.spot = own.middle(self, vec(0, 0, 0), vec(2, 4, 6))
    self.even = own.is_even(self, 4)
    self.odd = own.is_even(self, 3)
    self.turned = table.concat(own.backwards(self, { "a", "b", "c" }), ", ")
    own.rename(self, "done")
end
