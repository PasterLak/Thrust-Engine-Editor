using Thrust;

[Part]
public partial struct @KIND@
{
    public float Speed = 1f;
}

public static class @KIND@Script
{
    [Run]
    public static void Update(in Clock clock, ref Place place, in @KIND@ own)
    {
        place.Position.Y += own.Speed * clock.Delta;
    }
}
