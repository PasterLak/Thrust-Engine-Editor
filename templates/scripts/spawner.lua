local @KIND@ = part {
    what = "Ball",
    pause = 1,
    left = 0,
    most = 20,
}

function @KIND@:update(delta)
    self.left = self.left - delta
    if self.left > 0 or self.most == 0 then
        return
    end
    self.left = self.pause
    self.most = self.most - 1
    self:copy(self.what)
end
