using System;
using Thrust;

[Part]
public partial struct @KIND@
{
    public float Height = 3f;
    public float Seconds = 4f;
    public float Time;
}

public static class @KIND@Script
{
    static float Wave(in @KIND@ own, float time) =>
        (1f - MathF.Cos(time / own.Seconds * MathF.Tau)) * 0.5f * own.Height;

    [Run]
    public static void Update(in Clock clock, ref Place place, ref @KIND@ own)
    {
        place.Position.Y += Wave(own, own.Time + clock.Delta) - Wave(own, own.Time);
        own.Time += clock.Delta;
    }
}
