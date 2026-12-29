local PostLua = part { power = 0, note = "" }

PostLua:when("hear", "hit", function(self, message)
    self.power = self.power + message.power
    self.note = message.words
end)

return PostLua
