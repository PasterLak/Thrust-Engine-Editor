using Thrust;

[Part]
public partial struct @KIND@
{
    public int Count;
}

public static class @KIND@Script
{
    [Run]
    public static void Update(Touches touches, Entity self, ref @KIND@ own)
    {
        foreach (var touch in touches)
        {
            if (touch.Has(self)) own.Count++;
        }
    }
}
