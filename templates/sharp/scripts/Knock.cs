using System;
using Thrust;

[Part]
public partial struct Knock
{
    public float Quiet = 1f;
}

public static class KnockScript
{
    [Run]
    public static void Hit(Touches touches, Entity self, ref Sound sound, in Knock knock)
    {
        float hardest = 0f;
        foreach (var touch in touches)
        {
            if (touch.Has(self)) hardest = MathF.Max(hardest, touch.Speed);
        }
        if (hardest <= knock.Quiet) return;
        sound.Volume = Math.Clamp(hardest / 8f, 0.1f, 1f);
        sound.Start();
    }
}
