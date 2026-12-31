global using System;
global using System.Collections.Generic;
global using System.Linq;
global using System.Numerics;
global using Thrust;

using System.Runtime.InteropServices;
using System.Text;

namespace Thrust
{
    [AttributeUsage(AttributeTargets.Struct)]
    public sealed class PartAttribute : Attribute { }

    [AttributeUsage(AttributeTargets.Struct | AttributeTargets.Method)]
    public sealed class SharedAttribute : Attribute { }

    [AttributeUsage(AttributeTargets.Method)]
    public sealed class RunAttribute : Attribute { }

    [AttributeUsage(AttributeTargets.Method, AllowMultiple = true)]
    public sealed class WithAttribute<T> : Attribute { }

    [AttributeUsage(AttributeTargets.Method, AllowMultiple = true)]
    public sealed class WithoutAttribute<T> : Attribute { }

    public readonly record struct Entity(ulong Bits)
    {
        public static Entity None => default;
        public bool Exists => Bits != 0;
    }

    [StructLayout(LayoutKind.Sequential)]
    public readonly struct Touch
    {
        public readonly Entity First;
        public readonly Entity Second;
        public readonly float Speed;

        public bool Has(Entity own) => First == own || Second == own;
        public Entity Other(Entity own) => First == own ? Second : Second == own ? First : Entity.None;
    }

    public readonly unsafe ref struct Touches
    {
        readonly Touch* list;
        public readonly int Count;

        internal Touches(void* list, nuint count)
        {
            this.list = (Touch*)list;
            Count = (int)count;
        }

        public ref readonly Touch this[int index]
        {
            get
            {
                if ((uint)index >= (uint)Count) throw new IndexOutOfRangeException();
                return ref list[index];
            }
        }

        public ReadOnlySpan<Touch>.Enumerator GetEnumerator() => new ReadOnlySpan<Touch>(list, Count).GetEnumerator();
    }

    public readonly unsafe ref struct All<T> where T : unmanaged
    {
        readonly Entity* own;
        readonly T* list;
        public readonly int Count;

        internal All(void* own, void* list, nuint count)
        {
            this.own = (Entity*)own;
            this.list = (T*)list;
            Count = (int)count;
        }

        public ref readonly T this[int index]
        {
            get
            {
                if ((uint)index >= (uint)Count) throw new IndexOutOfRangeException();
                return ref list[index];
            }
        }

        public Entity Entity(int index) => (uint)index < (uint)Count ? own[index] : throw new IndexOutOfRangeException();
    }

    public enum Button { Forward, Back, Left, Right, Jump, Down, Run, Use, Fire, Aim, Accept, Cancel, Click = 31 }

    [System.Runtime.CompilerServices.InlineArray(32)]
    struct Names
    {
        uint first;
    }

    [StructLayout(LayoutKind.Sequential)]
    public readonly struct Controls
    {
        readonly uint held;
        readonly uint pressed;
        public readonly Vector2 Look;
        readonly Names names;

        uint Bit(string action)
        {
            var hash = 0x811C9DC5u;
            foreach (var letter in action.AsSpan().Trim())
            {
                if (letter > 127) return Bit(action.Trim().ToLowerInvariant(), true);
                hash = unchecked((hash ^ (uint)(letter is >= 'A' and <= 'Z' ? letter | 32 : letter)) * 0x01000193u);
            }
            return Bit(hash);
        }

        uint Bit(string action, bool _)
        {
            var hash = 0x811C9DC5u;
            foreach (var one in System.Text.Encoding.UTF8.GetBytes(action)) hash = unchecked((hash ^ one) * 0x01000193u);
            return Bit(hash);
        }

        uint Bit(uint hash)
        {
            for (var place = 0; place < 32; place++)
                if (names[place] == hash) return 1u << place;
            return 0;
        }

        public bool Held(string action) => (held & Bit(action)) != 0;
        public bool Pressed(string action) => (pressed & Bit(action)) != 0;

        public bool Held(Button button) => (held & (1u << (int)button)) != 0;
        public bool Pressed(Button button) => (pressed & (1u << (int)button)) != 0;

        float Axis(Button low, Button high) => (Held(high) ? 1f : 0f) - (Held(low) ? 1f : 0f);

        public Vector3 Walk
        {
            get
            {
                var way = new Vector3(Axis(Button.Left, Button.Right), 0f, Axis(Button.Forward, Button.Back));
                return way.LengthSquared() > 1f ? Vector3.Normalize(way) : way;
            }
        }
    }

    public partial struct Place
    {
        const float Radian = MathF.PI / 180f;

        public static Place At(Vector3 position) => new() { Position = position };

        public Quaternion Turn
        {
            readonly get => Quaternion.CreateFromYawPitchRoll(Rotation.Y * Radian, Rotation.X * Radian, Rotation.Z * Radian);
            set
            {
                var turn = Quaternion.Normalize(value);
                var (x, y, z, w) = (turn.X, turn.Y, turn.Z, turn.W);
                var pitch = MathF.Asin(Math.Clamp(2f * (w * x - y * z), -1f, 1f));
                var yaw = MathF.Atan2(2f * (x * z + w * y), 1f - 2f * (x * x + y * y));
                var roll = MathF.Atan2(2f * (x * y + w * z), 1f - 2f * (x * x + z * z));
                Rotation = new Vector3(pitch, yaw, roll) / Radian;
            }
        }

        public readonly Vector3 Forward => Vector3.Transform(-Vector3.UnitZ, Turn);
        public readonly Vector3 Right => Vector3.Transform(Vector3.UnitX, Turn);
    }

    public partial struct Sound
    {
        public void Start() => (Playing, At) = (true, 0f);
    }

    public partial struct Level
    {
        public void Go(string name) => Next = name;
    }

    public readonly partial struct Maker
    {
        readonly ulong slot;
        internal Maker(ulong slot) => this.slot = slot;
    }

    public sealed partial class Game
    {
        ulong state;
        ulong made;

        internal void Begin(ulong seed) => (state, made) = (seed, 0);

        public unsafe Maker Spawn()
        {
            Bridge.Put(Bridge.SpawnOne, 0, 0, null, 0);
            return new Maker(made++);
        }

        public unsafe void Remove(Entity entity) => Bridge.Put(Bridge.RemoveOne, 0, entity.Bits, null, 0);

        public void Log(string text) => Write(Bridge.Say, text);

        public void Send(string message) => Write(Bridge.Tell, message);

        public unsafe bool Heard(string message)
        {
            var hash = 0xCBF29CE484222325;
            var most = Encoding.UTF8.GetMaxByteCount(message?.Length ?? 0);
            if (most <= 512 && System.Text.Ascii.IsValid(message))
                foreach (var letter in message.AsSpan())
                    hash = (hash ^ (ulong)(letter == ' ' ? '_' : letter is >= 'A' and <= 'Z' ? letter | 32 : letter)) * 0x100000001B3;
            else
                foreach (var one in Encoding.UTF8.GetBytes((message ?? "").ToLowerInvariant().Replace(' ', '_'))) hash = (hash ^ one) * 0x100000001B3;
            return Bridge.Now->Get(Bridge.Now->World, Bridge.Radio, hash, null) != 0;
        }

        public void Know(string fact) => Bridge.Ask(0, fact);
        public void Forget(string fact) => Bridge.Ask(1, fact);
        public void ChangeFact(string fact) => Bridge.Ask(2, fact);
        public int CountFacts(string question) => int.Parse(Bridge.Ask(3, question));
        public bool IsTrue(string question) => CountFacts(question) > 0;
        public string[] FindFacts(string question) => Bridge.Ask(4, question).Split('\n', StringSplitOptions.RemoveEmptyEntries);
        public string FindFact(string question) => FindFacts(question).FirstOrDefault() ?? "";
        public string Why(string question) => Bridge.Ask(5, question);

        public void Think(Entity thing, string mind) => Bridge.Ask(6, thing.Bits + "\n" + mind);
        public string Doing(Entity thing) => Bridge.Ask(7, thing.Bits + "\n");
        public bool IsDoing(Entity thing, string deed) => Doing(thing) == deed;
        public string[] DeedWords(Entity thing) => Bridge.Ask(8, thing.Bits + "\n").Split('\n', StringSplitOptions.RemoveEmptyEntries);
        public void DeedDone(Entity thing) => Bridge.Ask(9, thing.Bits + "\n");
        public void DeedFailed(Entity thing) => Bridge.Ask(10, thing.Bits + "\n");
        public string GrowMap(string sample, int columns, int rows, int number) => Bridge.Ask(11, columns + "\n" + rows + "\n" + number + "\n" + sample);

        public bool Sees(Entity thing, string name, float reach = 1e9f, float angle = 360) =>
            Bridge.Ask(12, FormattableString.Invariant($"{thing.Bits}\n{reach}\n{angle}\n{name}")) == "1";

        /// <summary>All commands of ThrustScript for this thing: <c>game.Me(self).WalkTo("Door")</c>.</summary>
        public Me Me(Entity thing) => new(this, thing);

        static string Voice(Entity thing, string what, params string[] given) =>
            Bridge.Ask(13, thing.Bits + "\n" + string.Join('\u001f', given.Select(one => (one ?? "").Replace('\u001f', ' ')).Prepend(what)));

        static string Whole(float seconds) => seconds.ToString(System.Globalization.CultureInfo.InvariantCulture);

        static string[] Telling(float seconds, string until, string words, string name) =>
            name is null ? [Whole(seconds), until, words] : [Whole(seconds), until, words, name];

        /// <summary>Shows the words in a bubble above the thing, for good or for some seconds.</summary>
        public void Say(Entity thing, string words, float seconds = 0f) => Voice(thing, "say", Whole(seconds), words);

        /// <summary>Shows the words in the window of talks. Ask in each step: true in the step in which they were read.</summary>
        public bool Tell(Entity thing, string words, string name = null, float seconds = 0f) =>
            Voice(thing, "tell", Telling(seconds, "", words, name)) == "1";

        /// <summary>Shows the words until something is done. The player moves freely meanwhile.</summary>
        public bool TellUntil(Entity thing, string words, bool done, string name = null) =>
            Voice(thing, "tell", Telling(0f, done ? "1" : "0", words, name)) == "1";

        /// <summary>Lets the player choose. Ask in each step: the number of the answer from 1, or 0 as long as there is none.</summary>
        public int Ask(Entity thing, params string[] answers) =>
            answers.Length == 0 ? 0 : int.Parse(Voice(thing, "ask", answers));

        /// <summary>True while the player has to read or to choose.</summary>
        public bool IsTalking(Entity thing) => Voice(thing, "talking") == "1";

        /// <summary>A talk of many lines. The text remembers how far it went; it is empty before and after the talk.</summary>
        public Talk Talk(Entity thing, ref string memory) => new(this, thing, ref memory);

        static unsafe void Write(uint order, string text)
        {
            var bytes = Encoding.UTF8.GetBytes(text ?? "");
            fixed (byte* start = bytes) Bridge.Put(order, 0, 0, start, bytes.Length);
        }

        public float Random()
        {
            state += 0x9E3779B97F4A7C15;
            var mixed = (state ^ (state >> 30)) * 0xBF58476D1CE4E5B9;
            mixed = (mixed ^ (mixed >> 27)) * 0x94D049BB133111EB;
            return ((mixed ^ (mixed >> 31)) >> 40) / (float)(1 << 24);
        }

        public float Random(float low, float high) => low + (high - low) * Random();
    }

    public ref struct Talk
    {
        readonly Game game;
        readonly Entity thing;
        readonly ref string memory;
        int line;
        bool waits;

        internal Talk(Game game, Entity thing, ref string memory)
        {
            (this.game, this.thing) = (game, thing);
            this.memory = ref memory;
            if (string.IsNullOrEmpty(memory)) memory = ":";
        }

        string Next()
        {
            line++;
            var past = memory.Split(':');
            return line < past.Length - 1 ? past[line] : null;
        }

        bool Keep(string answer)
        {
            waits = answer is null;
            if (!waits) memory += answer + ":";
            return !waits;
        }

        /// <summary>True from the step in which the words were read.</summary>
        public bool Tell(string words, string name = null, float seconds = 0f)
        {
            if (waits) return false;
            return Next() is not null || Keep(game.Tell(thing, words, name, seconds) ? "0" : null);
        }

        /// <summary>True from the step in which it is done. The player moves freely meanwhile.</summary>
        public bool TellUntil(string words, bool done, string name = null)
        {
            if (waits) return false;
            return Next() is not null || Keep(game.TellUntil(thing, words, done, name) ? "0" : null);
        }

        /// <summary>The number of the chosen answer from 1, or 0 as long as there is none.</summary>
        public int Ask(params string[] answers)
        {
            if (waits) return 0;
            if (Next() is string known) return int.Parse(known);
            var chosen = game.Ask(thing, answers);
            return Keep(chosen > 0 ? chosen.ToString() : null) ? chosen : 0;
        }

        /// <summary>True only one time, in the step in which the talk comes to this place.</summary>
        public bool Once() => !waits && Next() is null && Keep("0");

        /// <summary>Write it at the end: true in the step in which all was said. The talk can then begin again.</summary>
        public bool End()
        {
            if (waits) return false;
            memory = "";
            return true;
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    unsafe struct Words
    {
        byte* start;
        nuint length;

        sealed record Known(byte[] Bytes, string Text);

        static readonly Dictionary<ulong, Known> known = new();
        static readonly List<nint> kept = new();

        public readonly string Text()
        {
            if (length == 0) return "";
            var bytes = new ReadOnlySpan<byte>(start, checked((int)length));
            var mark = 14695981039346656037ul;
            foreach (var one in bytes) mark = (mark ^ one) * 1099511628211ul;
            if (known.TryGetValue(mark, out var found) && bytes.SequenceEqual(found.Bytes)) return found.Text;
            if (known.Count > 4096) known.Clear();
            var text = Encoding.UTF8.GetString(bytes);
            known[mark] = new Known(bytes.ToArray(), text);
            return text;
        }

        public static Words Keep(string text)
        {
            if (string.IsNullOrEmpty(text)) return default;
            var size = Encoding.UTF8.GetByteCount(text);
            var place = (byte*)NativeMemory.Alloc((nuint)size);
            kept.Add((nint)place);
            Encoding.UTF8.GetBytes(text, new Span<byte>(place, size));
            return new Words { start = place, length = (nuint)size };
        }

        public static void Free()
        {
            foreach (var place in kept) NativeMemory.Free((void*)place);
            kept.Clear();
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    unsafe struct Call
    {
        public void** Columns;
        public nuint* Counts;
        public ulong Seed;
        public void* World;
        public delegate* unmanaged<void*, uint, ulong, void*, int> Get;
        public byte* Orders;
        public nuint OrdersLength;
        public byte* Error;
        public nuint ErrorLength;
    }

    [StructLayout(LayoutKind.Sequential)]
    unsafe struct Question
    {
        public byte* Text;
        public nuint Length;
        public byte* Answer;
        public nuint Room;
        public nuint Used;
    }

    [StructLayout(LayoutKind.Sequential)]
    unsafe struct Brief
    {
        public byte* Name;
        public byte* Text;
        public uint NameLength;
        public uint TextLength;
        public Vector4 Numbers;
        public uint Count;
    }

    static unsafe partial class Bridge
    {
        public const uint SpawnOne = 0, WithPart = 1, GivePart = 2, TakePart = 3, RemoveOne = 4, Say = 5, Tell = 6, Order = 7, Answer = 8, Brief = 9;
        public const uint Radio = uint.MaxValue, Rules = uint.MaxValue - 1, Short = uint.MaxValue - 2;

        static readonly Game game = new();
        static byte* orders;
        static nuint used, room;
        static byte[] failure = [];
        static GCHandle pinned;
        internal static Call* Now;

        static Game Begin(Call* call)
        {
            Now = call;
            used = 0;
            Words.Free();
            game.Begin(call->Seed);
            return game;
        }

        public static string Ask(ulong what, string text)
        {
            var given = Encoding.UTF8.GetBytes(text ?? "");
            var answer = new byte[256];
            while (true)
            {
                fixed (byte* start = given, place = answer)
                {
                    byte none = 0;
                    var question = new Question
                    {
                        Text = given.Length == 0 ? &none : start,
                        Length = (nuint)given.Length,
                        Answer = place,
                        Room = (nuint)answer.Length,
                    };
                    var good = Now->Get(Now->World, Rules, what, &question) != 0;
                    if (question.Used <= question.Room)
                    {
                        var words = Encoding.UTF8.GetString(answer, 0, (int)question.Used);
                        return good ? words : throw new ArgumentException(words);
                    }
                    answer = new byte[question.Used];
                }
            }
        }

        const char Piece = '\u001e';
        static readonly System.Globalization.CultureInfo Plain = System.Globalization.CultureInfo.InvariantCulture;

        static string[] Given(Call* call) =>
            Encoding.UTF8.GetString((byte*)call->Columns[0], (int)call->Counts[0]).Split('\u001f');
        static float Number(string text) =>
            float.TryParse(text, System.Globalization.NumberStyles.Float, Plain, out var value) ? value : throw new ArgumentException($"`{text}` is no number");
        static bool Flag(string text) => text == "1";
        static string[] List(string text) => text.Length == 0 ? [] : text.Split(Piece);
        static Vector3 Spot(string text)
        {
            var all = List(text);
            return all.Length < 3 ? throw new ArgumentException("vec(x, y, z) is missing") : new Vector3(Number(all[0]), Number(all[1]), Number(all[2]));
        }

        static void Reply(string text)
        {
            var bytes = Encoding.UTF8.GetBytes(text ?? "");
            fixed (byte* start = bytes) Put(Answer, 0, 0, start, bytes.Length);
        }
        static void Reply(double value) => Reply(((float)value).ToString("R", Plain));
        static void Reply(bool value) => Reply(value ? "1" : "");
        static void Reply(string[] value) => Reply(string.Join(Piece, value ?? []));
        static void Reply(Vector3 value) => Reply(new[] { value.X, value.Y, value.Z }.Select(one => one.ToString("R", Plain)).ToArray());

        static void End(Call* call)
        {
            call->Orders = orders;
            call->OrdersLength = used;
        }

        static bool IsOwn(string line)
        {
            var from = line.LastIndexOf(" in ", StringComparison.Ordinal);
            return from >= 0 && line.Contains(":line ") && !System.IO.Path.IsPathRooted(line[(from + 4)..].Trim());
        }

        static void Fail(Call* call, Exception error, string usual)
        {
            var trace = error.StackTrace ?? "";
            var place = trace.Split('\n').FirstOrDefault(IsOwn) ?? "";
            var from = place.LastIndexOf(" in ", StringComparison.Ordinal);
            place = from < 0 ? usual : place[(from + 4)..].Trim().Replace(":line ", ":").Replace('\\', '/');
            failure = Encoding.UTF8.GetBytes($"{place}: {error.GetType().Name}: {error.Message}");
            if (pinned.IsAllocated) pinned.Free();
            pinned = GCHandle.Alloc(failure, GCHandleType.Pinned);
            call->Error = (byte*)pinned.AddrOfPinnedObject();
            call->ErrorLength = (nuint)failure.Length;
            used = 0;
        }

        public static void Put(uint order, uint part, ulong entity, void* data, int size)
        {
            var whole = 24 + (((nuint)size + 7) & ~(nuint)7);
            if (used + whole > room)
            {
                room = Math.Max(room * 2, used + whole + 4096);
                orders = (byte*)NativeMemory.Realloc(orders, room);
            }
            var place = orders + used;
            *(uint*)place = order;
            *(uint*)(place + 4) = part;
            *(ulong*)(place + 8) = entity;
            *(ulong*)(place + 16) = (ulong)size;
            if (size > 0) Buffer.MemoryCopy(data, place + 24, size, size);
            used += whole;
        }
    }
}
