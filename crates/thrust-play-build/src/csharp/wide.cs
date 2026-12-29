using Thrust;

namespace Trial;

public enum Mood { Calm, Angry }

[Part]
public partial struct Wide
{
    public string Word = "start";
    public int Count = 3;
    public uint Mark;
    public bool Ready = true;
    public Vector2 Two = new(1, 2);
    public Vector3 Three = Vector3.UnitY;
    public Vector4 Four;
    public Quaternion Turn;
    public Entity Friend;
    public Mood Mood = Mood.Angry;
    public int Twice => Count * 2;
}

[Shared]
public partial struct Score
{
    public int Points;
}

public static class WideScript
{
    [Run, With<Look>, Without<Camera>]
    public static void Everything(in Clock clock, ref Score score, ref Wide wide, ref Place place, Entity self,
        All<Lamp> lamps, Touches touches, in Controls controls, Game game)
    {
        wide.Count += wide.Twice;
        wide.Word = $"{wide.Word}{touches.Count}";
        place.Turn = Quaternion.CreateFromYawPitchRoll(clock.Time, 0f, 0f);
        score.Points += lamps.Count;
        if (game.Get(wide.Friend, out Look look)) game.Log(look.Model + place.Forward);
        if (controls.Pressed(Button.Fire)) game.Give(self, new Lamp { Power = game.Random(1f, 2f) });
        if (wide.Mood == Mood.Calm) game.Take<Lamp>(self);
        if (score.Points > 100) game.Remove(self);
        game.Know("has_key(player, red_key)");
        game.ChangeFact("stage(quest, 2)");
        if (game.IsTrue("can_open(player, red_door)")) game.Log(game.FindFact("can_open(Who, red_door)") + game.Why("can_open(player, red_door)"));
        if (game.IsDoing(self, "flee") && game.DeedWords(self).Length > 0) game.DeedDone(self);
        if (game.Doing(self) == "") game.Think(self, "guard"); else game.DeedFailed(self);
        game.Log(game.GrowMap("00\n01", 4, 4, 1));
        if (game.Sees(self, "Player") || game.Sees(self, "Player", 6, 90)) game.Log("seen");
        game.Say(self, "Hello", 2);
        if (!game.IsTalking(self) && game.Tell(self, "Stop", "Guard")) game.Log("read");
        if (game.TellUntil(self, "Walk", true) && game.Ask(self, "Yes", "No") == 1) game.Say(self, "Good");
        var talk = game.Talk(self, ref wide.Word);
        talk.Tell("Who are you?", seconds: 2);
        if (talk.Ask("A friend.", "Nobody.") == 1 && talk.Once()) score.Points++;
        talk.TellUntil("Go on.", score.Points > 3);
        if (talk.End()) game.Log("over");
        if (game.CountFacts("has_key(Who, _)") > 3) game.Forget("has_key(_, _)");
    }

    [Run]
    public static void Once(ref Level level, in Score score)
    {
        if (score.Points > 1000) level.Go("next");
    }
}
