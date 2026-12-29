using Thrust;

[Part]
public partial struct BySharp
{
    public float Speed;
    public float Robot;
    public float Robots;
    public float Mixed;
    public string News = "";
    public float Digs;
    public string Word = "";
    public bool Told;
    public string Chosen = "";
    public bool Begun;
    public float Left = 0.5f;
}

public static class BySharpScript
{
    static float Mix(ref Everyone everyone, float one, float two)
    {
        everyone.Coins++;
        return (one + two) / 2;
    }

    [Run]
    public static void Go(in Clock clock, ref BySharp own, ref Everyone everyone, Entity self, Game game)
    {
        var me = game.Me(self);
        if (!own.Begun)
        {
            own.Begun = true;
            own.Speed = me.GetNumber("Legs.speed");
            me.Set("Legs.speed", 8);
            own.Robot = game.Me(me.Nearest("Robot")).X;
            own.Robots = me.All("Robot").Length;
            own.Mixed = Mix(ref everyone, 1, 2) + 8;
            me.SetList("names", [.. me.GetList("names"), "sharp"]);
            me.Print("sharp");
        }
        if (own.Left > 0)
        {
            me.Glide(own.Left, 3, 4);
            me.TurnSlowly(180 * own.Left, "y", own.Left);
            own.Left -= clock.Delta;
        }
        if (!own.Told && me.Tell("Hello", null, 0.1f))
        {
            own.Told = true;
            me.Send("done");
        }
        else if (own.Told && own.Chosen == "" && me.Ask("Ada", "Bruno") is var place and > 0)
        {
            own.Chosen = place == 1 ? "Ada" : "Bruno";
        }
        foreach (var message in me.Messages) own.News += message + " ";
        if (me.IsDoing("dig"))
        {
            own.Word = me.DeedWord(1) + me.DeedWord(2);
            if (++own.Digs == 3) me.DeedDone();
        }
        if (me.IsDoing("rest")) me.DeedFailed();
    }
}
