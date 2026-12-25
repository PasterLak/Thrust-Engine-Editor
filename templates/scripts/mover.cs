using System.Numerics;
using Thrust;

[Part]
public partial struct @KIND@
{
    public float Speed = 5f;
}

public static class @KIND@Script
{
    [Run]
    public static void Update(in Controls controls, ref Body body, in @KIND@ own)
    {
        Vector3 wanted = controls.Walk * own.Speed;
        body.Velocity.X = wanted.X;
        body.Velocity.Z = wanted.Z;
    }
}
