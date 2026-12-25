using Thrust;

[Part]
public partial struct Spin
{
    public float Speed = 45f;
}

public static class SpinScript
{
    [Run]
    public static void Turn(in Clock clock, ref Place place, in Spin spin)
    {
        place.Rotation.Y = (place.Rotation.Y + spin.Speed * clock.Delta) % 360f;
    }
}
