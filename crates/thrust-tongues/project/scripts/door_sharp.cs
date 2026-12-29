using Thrust;

[Part]
public partial struct DoorSharp
{
    public string Door = "";
    public float Coins;
}

public static class DoorSharpScript
{
    [Run]
    public static void Enter(ref DoorSharp own, Entity self, Game game)
    {
        if (own.Coins > 0) return;
        var me = game.Me(self);
        var data = me.SceneData();
        own.Door = data.GetProperty("door").GetString() ?? "";
        own.Coins = data.GetProperty("coins").GetSingle() + 1;
        me.LoadScene("scenes/cave.scene.json", new { coins = own.Coins, door = own.Door, at = new Vector3(1, 2, 3) });
    }
}
