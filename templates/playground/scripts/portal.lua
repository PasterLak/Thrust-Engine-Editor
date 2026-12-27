local Portal = part {
    scene = "main",
}

function Portal:touch(other)
    if other == "Player" then
        self:go_to_scene(self.scene)
    end
end
