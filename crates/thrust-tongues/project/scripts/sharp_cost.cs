using Thrust;

[Part]
public partial struct SharpCost
{
    public float Kind;
    public float A;
    public string Said = "";
}

public static class SharpCostScript
{
    [Run]
    public static void Go(ref SharpCost own, ref Place place, in Clock clock, in Controls controls, Entity self, Game game)
    {
        var me = game.Me(self);
        for (var time = 0; time < 10; time++)
            switch ((int)own.Kind)
            {
                case 0: break;
                case 1: own.A += clock.Delta; break;
                case 2: place.Rotation.Y += own.A; break;
                case 3: for (var turn = 0; turn < 100; turn++) own.A = own.A * 0.5f + turn; break;
                case 4: own.A = me.X; break;
                case 5: me.X = 1f; break;
                case 6: me.Turn(1f); break;
                case 7: own.A = me.DistanceTo("Ball"); break;
                case 8: own.A = me.Random(1f, 6f); break;
                case 9: if (me.IsDoing("run")) own.A = 1f; break;
                case 10: if (me.Pressed("space")) own.A = 1f; break;
                case 11: own.A = me.Position().Y; break;
                case 12: if (controls.Held("jump")) own.A = 1f; break;
                case 13: if (game.Heard("go")) own.A = 1f; break;
                case 14: me.Follow("Ball", 1f); break;
                case 15: own.A = game.Random(1f, 6f); break;
            }
    }
}
