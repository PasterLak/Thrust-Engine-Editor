local Plate = part {
    gate = "Gate",
    seconds = 6,
}

function Plate:touch()
    self:set(self.gate .. ".Gate.left", self.seconds)
end
