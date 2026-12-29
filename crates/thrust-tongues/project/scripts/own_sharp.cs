using System;
using Thrust;

public static class OwnSharp
{
    [Shared]
    public static float PushUp(Me me, float far)
    {
        var high = me.Y + far;
        me.Move(0, far, 0);
        return high;
    }

    [Shared]
    public static string Greet(string name, int times, bool loud)
    {
        var words = "";
        for (var step = 0; step < times; step++) words += loud ? "HEY " : "hey ";
        return words + name;
    }

    [Shared]
    public static Vector3 Middle(Vector3 one, Vector3 two) => (one + two) * 0.5f;

    [Shared]
    public static bool IsEven(int value) => value % 2 == 0;

    [Shared]
    public static string[] Backwards(string[] list)
    {
        Array.Reverse(list);
        return list;
    }

    [Shared]
    public static void Rename(Me me, string text) => me.Words = text;
}
