using Thrust;

[Part]
public partial struct @KIND@
{
    public float Pause = 1f;
    public float Left;
    public int Most = 20;
}

public static class @KIND@Script
{
    [Run]
    public static void Update(in Clock clock, in Place place, ref @KIND@ own, Game game)
    {
        own.Left -= clock.Delta;
        if (own.Left > 0f || own.Most <= 0) return;
        own.Left = own.Pause;
        own.Most--;
        game.Spawn()
            .With(Place.At(place.Position))
            .With(new Look { Shape = Shape.Ball })
            .With(new Body());
    }
}
