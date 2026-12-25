using Thrust;

[Part]
public partial struct Beacon
{
    public float Power = 60f;
    public bool Lit;
    public bool Reached;
}

public static class BeaconScript
{
    [Run]
    public static void Shine(in Clock clock, in Everyone everyone, in Place place, ref Beacon beacon, ref Lamp lamp,
        All<Person> people, Game game)
    {
        if (!beacon.Lit && everyone.Sparks >= everyone.Needed)
        {
            beacon.Lit = true;
            game.Send("lit");
        }
        var wanted = beacon.Lit ? beacon.Power * (1f + 0.15f * MathF.Sin(clock.Time * 5f)) : 0f;
        lamp.Power += (wanted - lamp.Power) * MathF.Min(1f, clock.Delta * 2f);
        for (var index = 0; index < people.Count; index++)
        {
            if (!beacon.Lit || beacon.Reached || !game.Get(people.Entity(index), out Place person)) continue;
            var way = person.Position - place.Position;
            way.Y = 0f;
            if (way.Length() > 5f) continue;
            beacon.Reached = true;
            game.Send("home");
        }
    }
}
