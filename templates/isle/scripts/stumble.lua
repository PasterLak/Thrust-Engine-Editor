local Stumble = part {
    up = 1,
}

shared { push_x = 0, push_z = 0 }

function Stumble:message(name)
    if name == "hit" then
        self:fall_over(shared.push_x, self.up, shared.push_z)
    end
end
