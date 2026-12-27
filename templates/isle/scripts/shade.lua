local Shade = part {
    sees = 11,
    calm = 0,
}

shared { lives = 3, push_x = 0, push_z = 0 }

function Shade:update(delta)
    self.calm = math.max(self.calm - delta, 0)
    local far = self:distance_to("Player")
    local hunts = self.calm == 0 and far < self.sees and shared.lives > 0
    local follows = self:get("Walker.follow") ~= ""
    if hunts and not follows then
        self:walk_to("Player")
    elseif follows and not hunts then
        self:stop_walking()
    end
    if hunts and far < 1.3 then
        local way = (self:get("Player.Place.position") - self:position()):unit() * 3
        shared.push_x, shared.push_z = way.x, way.z
        shared.lives = shared.lives - 1
        self.calm = 5
        self:send("hit")
    end
end
