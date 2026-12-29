local DoorLua = part { door = "", coins = 0 }

function DoorLua:start()
    local data = self:scene_data()
    self.door, self.coins = data.door, data.coins + 1
    self:load_scene("scenes/cave.scene.json", { door = self.door, coins = self.coins, at = vec(1, 2, 3) })
end
