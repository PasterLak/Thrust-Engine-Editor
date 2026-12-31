
namespace Thrust
{
    /// <summary>A thing as a command names it: by its name, or exactly this one.</summary>
    public readonly struct Who
    {
        internal readonly string Text;
        Who(string text) => Text = text ?? "";
        public static implicit operator Who(string name) => new(name);
        public static implicit operator Who(Entity thing) => new("\u0001" + thing.Bits);
    }

    /// <summary>
    /// A thing with all commands of ThrustScript. Questions are answered at once and see what was there before the
    /// method began. What changes the thing happens after the method, after its `ref` values were written.
    /// </summary>
    public sealed class Me
    {
        const char Apart = '\u001f';
        static readonly System.Globalization.CultureInfo Plain = System.Globalization.CultureInfo.InvariantCulture;
        readonly Game game;
        public readonly Entity Entity;

        internal Me(Game game, Entity thing) => (this.game, Entity) = (game, thing);

        static string Of(float value) => value.ToString("R", Plain);
        static string Of(bool value) => value ? "1" : "0";
        static string Line(string name, string[] given) =>
            string.Join(Apart, given.Select(one => (one ?? "").Replace(Apart, ' ')).Prepend(name));

        const int Room = 512;

        static bool Fits(string name, string text) => (name.Length + text.Length) * 3 + 32 <= Room && !text.Contains(Apart);

        unsafe bool Short(string name, string text, ref Vector4 numbers, uint count)
        {
            text ??= "";
            if (!Fits(name, text)) return false;
            var place = stackalloc byte[Room];
            var first = System.Text.Encoding.UTF8.GetBytes(name, new Span<byte>(place, Room));
            var second = System.Text.Encoding.UTF8.GetBytes(text, new Span<byte>(place + first, Room - first));
            var brief = new Brief
            {
                Name = place,
                Text = place + first,
                NameLength = (uint)first,
                TextLength = (uint)second,
                Numbers = numbers,
                Count = count,
            };
            if (Bridge.Now->Get(Bridge.Now->World, Bridge.Short, Entity.Bits, &brief) == 0) return false;
            numbers = brief.Numbers;
            return true;
        }

        unsafe bool Order(string name, string text, Vector4 numbers, uint count)
        {
            text ??= "";
            if (!Fits(name, text)) return false;
            var place = stackalloc byte[Room];
            *(Vector4*)place = numbers;
            var used = 16 + System.Text.Encoding.UTF8.GetBytes(name, new Span<byte>(place + 16, Room - 16));
            place[used++] = (byte)Apart;
            used += System.Text.Encoding.UTF8.GetBytes(text, new Span<byte>(place + used, Room - used));
            Bridge.Put(Bridge.Brief, count, Entity.Bits, place, used);
            return true;
        }

        void Do(string name, float one) => Order(name, "", new Vector4(one, 0f, 0f, 0f), 1);
        void Do(string name, float one, float two) => Order(name, "", new Vector4(one, two, 0f, 0f), 2);
        void Do(string name, float one, float two, float three) => Order(name, "", new Vector4(one, two, three, 0f), 3);
        void Do(string name) => Order(name, "", default, 0);
        void Do(string name, string text)
        {
            if (!Order(name, text, default, 0)) Post(name, text);
        }
        void Do(string name, string text, float one)
        {
            if (!Order(name, text, new Vector4(0f, one, 0f, 0f), 2)) Post(name, text, Of(one));
        }
        void Do(string name, params string[] given) => Post(name, given);

        unsafe void Post(string name, params string[] given)
        {
            var bytes = System.Text.Encoding.UTF8.GetBytes(Line(name, given));
            fixed (byte* start = bytes) Bridge.Put(Bridge.Order, 0, Entity.Bits, start, bytes.Length);
        }

        string Text(string name, params string[] given) => Bridge.Ask(14, Entity.Bits + "\n" + Line(name, given));
        bool Flag(string name, string text = "")
        {
            Vector4 found = default;
            return Short(name, text, ref found, 0) ? found.X != 0f : Text(name, text) == "1";
        }
        float Number(string name, string text = "")
        {
            Vector4 found = default;
            return Short(name, text, ref found, 0) ? found.X : Read(Text(name, text));
        }
        float Number(string name, float one, float two = 0f)
        {
            var found = new Vector4(one, two, 0f, 0f);
            return Short(name, "", ref found, 2) ? found.X : Read(Text(name, Of(one), Of(two)));
        }
        Vector3 Spot(string name)
        {
            Vector4 found = default;
            return Short(name, "", ref found, 0) ? new Vector3(found.X, found.Y, found.Z) : Spot(name, []);
        }
        bool Flag(string name, params string[] given) => Text(name, given) == "1";
        float Number(string name, params string[] given) => Read(Text(name, given));
        static float Read(string text) => float.TryParse(text, System.Globalization.NumberStyles.Float, Plain, out var value) ? value : 0f;

        string[] List(string name, params string[] given)
        {
            var text = Text(name, given);
            return text.Length == 0 ? [] : text.Split(Apart);
        }

        Vector3 Spot(string name, params string[] given)
        {
            var all = List(name, given);
            return all.Length < 3 ? default : new Vector3(Read(all[0]), Read(all[1]), Read(all[2]));
        }

        public float X { get => Number("x"); set => Do("set_x", value); }
        public float Y { get => Number("y"); set => Do("set_y", value); }
        public float Z { get => Number("z"); set => Do("set_z", value); }
        public float Direction { get => Number("direction"); set => Do("set_direction", value); }
        public float Size { get => Number("size"); set => Do("set_size", value); }
        public string Words { get => Text("words"); set => Do("set_words", value); }
        public float Value { get => Number("value"); set => Do("set_value", value); }
        public string Name => Text("name");
        public float Time => Number("time");
        public float Delta => Number("delta");
        public bool Flat => Flag("flat");

        /// <summary>True in the first step of a copy.</summary>
        public bool Copied => Flag("copied");
        /// <summary>All messages that were sent in the last step.</summary>
        public string[] Messages => List("messages");

        public void Move(float x, float y, float z = 0f) => Do("move", x, y, z);
        public void Put(float x, float y, float z = 0f) => Do("put", x, y, z);
        public void Put(Vector3 place) => Put(place.X, place.Y, place.Z);
        public void Put(Who who) => GoTo(who);
        public void GoTo(Who who) => Do("go_to", who.Text);
        public void Forward(float steps) => Do("forward", steps);
        public void Turn(float degrees) => Do("turn", degrees);
        public void Face(Who who) => Do("face", who.Text);
        public void Follow(Who who, float speed) => Do("follow", who.Text, speed);
        public void WalkTo(Who who) => Do("walk_to", who.Text);
        public void StopWalking() => Do("stop_walking");
        public bool HasArrived() => Flag("has_arrived");
        public void Trail(Who who, float softness = 0.2f) => Do("trail", who.Text, softness);
        public void Walk(float speed) => Do("walk", speed);
        public Vector3 Steer() => Spot("steer");
        public void RunAndJump(float speed, float jump) => Do("run_and_jump", speed, jump);
        public void Push(float x, float y, float z = 0f) => Do("push", x, y, z);
        public void SetVelocity(float x, float y) => Do("set_velocity", x, y);
        public void SetVelocity(float x, float y, float z) => Do("set_velocity", x, y, z);
        public Vector3 Velocity() => Spot("velocity");
        public Vector3 Position() => Spot("position");
        public void JumpUp(float speed) => Do("jump_up", speed);
        public void HoldStill(bool still = true) => Do("hold_still", Of(still));
        public void Bounce() => Do("bounce");
        public void StayOnScreen() => Do("stay_on_screen");
        public bool Grounded() => Flag("grounded");
        public void Rotate(float degrees, string axis) => Do("rotate", Of(degrees), axis);
        public void SetTurn(string axis, float degrees) => Do("set_turn", axis, degrees);
        public void TurnAll(float x, float y, float z) => Do("turn_all", x, y, z);
        public float RotationOf(string axis) => Number("rotation_of", axis);
        public void LookAt(Who who) => Do("look_at", who.Text);
        public void TurnTowards(Who who, float degrees) => Do("turn_towards", who.Text, degrees);
        public float WayTo(Who who) => Number("way_to", who.Text);
        public void SpinBody(float degrees, string axis) => Do("spin_body", Of(degrees), axis);
        /// <summary>One step of the way. Call it in each step, with the seconds that are left.</summary>
        public void Glide(float seconds, float x, float y) => Do("glide", seconds, x, y);
        /// <summary>One step of the turn. Call it in each step, with the degrees and the seconds that are left.</summary>
        public void TurnSlowly(float degrees, string axis, float seconds) => Do("turn_slowly", Of(degrees), axis, Of(seconds));

        public void Paint(float red, float green, float blue) => Do("paint", red, green, blue);
        public void SeeThrough(float percent) => Do("see_through", percent);
        public void Grow(float percent) => Do("grow", percent);
        public void Hide() => Do("hide");
        public void Show() => Do("show");
        public void SetPicture(string file) => Do("set_picture", file);
        public void SetFigure(string name) => Do("set_figure", name);
        public void SetFrame(float frame) => Do("set_frame", frame);
        public void NextFrame() => Do("next_frame");
        public void Animate(float first, float last, float pace) => Do("animate", first, last, pace);
        public void Mirror(bool on = true) => Do("mirror", Of(on));
        public void SetLayer(float layer) => Do("set_layer", layer);
        public void SetSparks(float rate) => Do("set_sparks", rate);
        public void Burst(float count) => Do("burst", count);
        public void Write(string text) => Do("write", text);
        public void CameraHeight(float height) => Do("camera_height", height);
        public void Act(string clip) => Do("act", clip);
        public void ActOnce(string clip) => Do("act_once", clip);
        public void ActOver(string clip = "") => Do("act_over", clip);
        public void ActOverOnce(string clip) => Do("act_over_once", clip);
        public bool HasActed() => Flag("has_acted");
        public void StartTrack() => Do("start_track");
        public void StopTrack() => Do("stop_track");
        public void StartFilm(float seconds = 0f) => Do("start_film", seconds);
        public void StopFilm() => Do("stop_film");
        public float FilmTime() => Number("film_time");
        /// <summary>Fills the tile map of this thing with a map like the one of the sample.</summary>
        public void GrowMap(Who sample, int columns, int rows, int number) => Do("grow_map", sample.Text, Of(columns), Of(rows), Of(number));

        public void Say(string text, float seconds = 0f) => game.Say(Entity, text, seconds);
        public bool Tell(string words, string who = null, float seconds = 0f) => game.Tell(Entity, words, who, seconds);
        public bool TellUntil(string words, bool done, string who = null) => game.TellUntil(Entity, words, done, who);
        public int Ask(params string[] choices) => game.Ask(Entity, choices);
        public bool Talking() => game.IsTalking(Entity);
        public void Print(string text) => Do("print", text);
        public void PlaySound(string file = "") => Do("play_sound", file);
        public void StopSounds() => Do("stop_sounds");
        public void SetVolume(float percent) => Do("set_volume", percent);

        public void Send(string message) => Do("send", message);
        /// <summary>Sends values along: me.Send("hit", new { power = 5 }, to: enemy). Without to everybody gets it.</summary>
        public void Send(string message, object data, string to = "") =>
            Do("send", message, System.Text.Json.JsonSerializer.Serialize(data, Relaxed), to);
        /// <summary>What came along with the messages of this name: letter.GetProperty("power").GetSingle().</summary>
        public System.Text.Json.JsonElement[] Letters(string message) =>
            System.Array.ConvertAll(List("letters", message), text => System.Text.Json.JsonDocument.Parse(text).RootElement);
        static readonly System.Text.Json.JsonSerializerOptions Relaxed = new()
        {
            Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
            Converters = { new Axes() },
            DefaultIgnoreCondition = System.Text.Json.Serialization.JsonIgnoreCondition.WhenWritingNull,
        };
        sealed class Axes : System.Text.Json.Serialization.JsonConverter<Vector3>
        {
            public override Vector3 Read(ref System.Text.Json.Utf8JsonReader reader, System.Type type, System.Text.Json.JsonSerializerOptions options)
            {
                var all = System.Text.Json.JsonDocument.ParseValue(ref reader).RootElement.GetProperty("vec");
                return new Vector3(all[0].GetSingle(), all[1].GetSingle(), all[2].GetSingle());
            }
            public override void Write(System.Text.Json.Utf8JsonWriter writer, Vector3 value, System.Text.Json.JsonSerializerOptions options) =>
                writer.WriteRawValue(System.FormattableString.Invariant($"{{\"vec\":[{value.X},{value.Y},{value.Z}]}}"));
        }
        public bool Heard(string message) => Flag("heard", message);
        /// <summary>The luck of the game, the same as in the other languages.</summary>
        public float Random(float low, float high) => Number("random", low, high);
        public void GoToScene(string name) => Do("go_to_scene", name);
        /// <summary>Loads the scene of this file: me.LoadScene("cave").</summary>
        public void LoadScene(string name) => Do("load_scene", name);
        /// <summary>Takes values along: me.LoadScene("cave", new { door = "left" }). The new scene reads them with SceneData().</summary>
        public void LoadScene(string name, object data) =>
            Do("load_scene", name, System.Text.Json.JsonSerializer.Serialize(data, Relaxed));
        /// <summary>What this scene was loaded with: me.SceneData().TryGetProperty("door", out var door).</summary>
        public System.Text.Json.JsonElement SceneData() =>
            System.Text.Json.JsonDocument.Parse(Text("scene_data")).RootElement;
        public void Restart() => Do("restart");
        /// <summary>Copies this thing with all of its scripts.</summary>
        public void Copy() => Do("copy", "");
        public void Copy(Who who) => Do("copy", who.Text);
        /// <summary>Makes the things of a prefab here, at the end of the step.</summary>
        public void Make(string prefab) => Do("make", prefab);
        public void Make(string prefab, float x, float y, float z = 0f) => Do("make", prefab, Of(x), Of(y), Of(z));
        public void Make(string prefab, Vector3 place) => Make(prefab, place.X, place.Y, place.Z);
        /// <summary>100 is the usual speed of time, 5 the slowest and 200 the fastest.</summary>
        public void GameSpeed(float percent) => Do("game_speed", percent);
        public void ShakeCamera(float strength, float seconds = 0.3f) => Do("shake_camera", strength, seconds);
        public void ShakePad(float percent, float seconds = 0.2f) => Do("shake_pad", percent, seconds);
        public void Remove() => Do("remove");
        public void OpenMenu(string name) => Do("open_menu", name);
        public void CloseMenu(string name) => Do("close_menu", name);
        public void Tune(string what, float percent) => Do("tune", what, percent);
        public void SaveGame(string name) => Do("save_game", name);
        public void LoadGame(string name) => Do("load_game", name);
        public bool HasSave(string name) => Flag("has_save", name);
        public void Remember(string name, float number) => Do("remember", name, number);
        public float Recall(string name) => Number("recall", name);
        public void RememberText(string name, string words) => Do("remember_text", name, words);
        public string RecallText(string name) => Text("recall_text", name);
        public void Quit() => Do("quit");

        public bool Touches(Who who) => Flag("touches", who.Text);
        public float DistanceTo(Who who) => Number("distance_to", who.Text);
        public bool Sees(Who who, float reach = 1e9f, float angle = 360f) => Flag("sees", who.Text, Of(reach), Of(angle));
        /// <summary>The name of the first solid thing in the way this thing looks, or an empty text.</summary>
        public string ThingAhead(float reach) => Text("thing_ahead", Of(reach));
        /// <summary>How far the way ahead is free, at most `reach`.</summary>
        public float FreeAhead(float reach) => Number("free_ahead", reach);
        public int CountOf(Who who) => (int)Number("count_of", who.Text);
        /// <summary>The nearest thing with this name, or `Entity.None`.</summary>
        public Entity Nearest(Who who) => All("nearest", who).FirstOrDefault();
        public Entity[] All(Who who) => All("all", who);
        Entity[] All(string name, Who who) => List(name, who.Text).Select(one => new Entity(ulong.Parse(one))).ToArray();
        public Vector2 MouseAt() => new(Spot("mouse_at").X, Spot("mouse_at").Y);
        public bool Clicked() => Flag("clicked");
        public bool Holds(string key) => Flag("holds", key);
        public bool Pressed(string key) => Flag("pressed", key);
        public bool Released(string key) => Flag("released", key);
        public bool MouseOn(string what) => Flag("mouse_on", what);
        public float KeysWay(string side) => Number("keys_way", side);

        public uint NearestBody(float reach, Who but = default) => uint.Parse(Text("nearest_body", Of(reach), but.Text));
        public uint BodyAhead(float reach, Who but = default) => uint.Parse(Text("body_ahead", Of(reach), but.Text));
        public Vector3 BodyPosition(uint id) => Spot("body_position", id.ToString());
        public bool PullBody(uint id, Vector3 to, float strength = 12f) =>
            Flag("pull_body", id.ToString(), Of(to.X), Of(to.Y), Of(to.Z), Of(strength));
        public bool ThrowBody(uint id, Vector3 way) => Flag("throw_body", id.ToString(), Of(way.X), Of(way.Y), Of(way.Z));
        public bool PullAhead(uint id, float away) => Flag("pull_ahead", id.ToString(), Of(away));
        public bool ThrowAhead(uint id, float speed) => Flag("throw_ahead", id.ToString(), Of(speed));
        public Vector3 FromOwn(float x, float y, float z) => Spot("from_own", Of(x), Of(y), Of(z));
        public Vector3 IntoOwn(float x, float y, float z) => Spot("into_own", Of(x), Of(y), Of(z));

        public bool Known(string fact) => Flag("known", fact);
        public void Know(string fact) => Text("know", fact);
        public void Forget(string fact) => Text("forget", fact);
        public void ChangeFact(string fact) => Text("change_fact", fact);
        public string FindFact(string fact) => Text("find_fact", fact);
        public string[] FindFacts(string fact) => List("find_facts", fact);
        /// <summary>Of all things that fit the one that is nearest to this thing, or an empty text.</summary>
        public string NearestFact(string fact) => Text("nearest_fact", fact);
        public int CountFacts(string fact) => (int)Number("count_facts", fact);
        public string Why(string fact) => Text("why", fact);

        public void Think(string mind) => Text("think", mind);
        public string Doing() => Text("doing");
        public bool IsDoing(string deed) => Flag("is_doing", deed);
        public string DeedWord(int place) => Text("deed_word", Of(place));
        public void DeedDone() => Text("deed_done");
        public void DeedFailed() => Text("deed_failed");

        /// <summary>All names on the cheapest way, with both ends. Empty if there is none.</summary>
        public string[] Way(string graph, Who from, Who to) => List("way", graph, from.Text, to.Text);
        /// <summary>The cost of the cheapest way, -1 if there is none.</summary>
        public float WayCost(string graph, Who from, Who to) => Number("way_cost", graph, from.Text, to.Text);
        public string NextOnWay(string graph, Who from, Who to) => Text("next_on_way", graph, from.Text, to.Text);
        public string[] Reach(string graph, Who from, float cost) => List("reach", graph, from.Text, Of(cost));
        public void Link(string graph, Who from, Who to, float cost = 1f) => Text("link", graph, from.Text, to.Text, Of(cost));
        public void Unlink(string graph, Who from, Who to) => Text("unlink", graph, from.Text, to.Text);

        /// <summary>Any value as text: `Legs.speed` of this thing, `Door.Place.position.y`, `Weather.rain`, a shared `coins`.</summary>
        public string Get(string path) => Text("get", path);
        public float GetNumber(string path) => Read(Get(path));
        public string[] GetList(string path) => List("get_list", path);
        public bool IsOn(string path) => Flag("is_on", path);
        public void Set(string path, string value) => Do("set", path, value);
        public void Set(string path, float value) => Set(path, Of(value));
        public void Set(string path, bool value) => Set(path, value ? "true" : "false");
        public void SetList(string path, params string[] items) => Do("set_list", items.Prepend(path).ToArray());
    }
}
