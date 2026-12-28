local Stumble = part {
    up = 2,
    seconds = 1.6,
}

shared { push_x = 0, push_z = 0 }

function Stumble:message(name)
    if name == "hit" then
        self:push(shared.push_x, self.up, shared.push_z)
        self:set("Player.dazed", self.seconds)
        self:act_once("Tumble")
    end
end
