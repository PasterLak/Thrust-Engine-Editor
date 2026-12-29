using Thrust;

[Part]
public partial struct PostSharp
{
    public float Power;
    public string Note = "";
}

public static class PostSharpScript
{
    [Run]
    public static void Go(ref PostSharp own, Entity self, Game game)
    {
        foreach (var letter in game.Me(self).Letters("hit"))
        {
            own.Power += letter.GetProperty("power").GetSingle();
            own.Note = letter.GetProperty("words").GetString();
        }
    }
}

[Part]
public partial struct SendsSharp
{
    public bool Done;
}

public static class SendsSharpScript
{
    [Run]
    public static void Go(ref SendsSharp own, Entity self, Game game)
    {
        if (own.Done) return;
        own.Done = true;
        var me = game.Me(self);
        me.Send("hit", new { power = 5, words = "a \"б\"" });
        me.Send("hit", new { power = 2.5, words = "a \"б\"" }, to: "One");
    }
}
