using System.Numerics;
using Thrust;

[Part]
public partial struct Runner
{
    public float Speed = 5f;
    public float Jump = 6f;
}

public static class RunnerScript
{
    [Run]
    public static void Walk(in Controls controls, ref Body body, ref Sound sound, in Runner runner)
    {
        float hurry = controls.Held(Button.Run) ? 2f : 1f;
        Vector3 wanted = controls.Walk * runner.Speed * hurry;
        body.Velocity.X = wanted.X;
        body.Velocity.Z = wanted.Z;
        if (body.Grounded && controls.Pressed(Button.Jump))
        {
            body.Velocity.Y = runner.Jump;
            sound.Start();
        }
    }
}
