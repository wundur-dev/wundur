// Written by Wundur (character_export, unity_script). The same turns as in its own viewer: crates/wundur-human/src/joints.rs.
using UnityEngine;

/// <summary>
/// Moves the helper bones (Helper_*) of a character exported from Wundur, whatever animation plays: Mixamo's, your
/// own, or hands placed by IK. They keep elbows, knees, shoulders, hips, wrists and ankles full where they bend, and let a
/// forearm turn along with the hand and a shin with the foot. Put it on the character, anywhere at or above its bones. Without the helper bones it
/// does nothing.
/// </summary>
[DisallowMultipleComponent]
[DefaultExecutionOrder(20000)]   // after the Animator, IK and anything else that moves bones in LateUpdate
[AddComponentMenu("Wundur/Wundur Joints")]
public sealed class WundurJoints : MonoBehaviour
{
    struct Bone
    {
        public Transform At;
        public Quaternion Back;   // undoes the turn it rests with
    }

    struct Helper
    {
        public Transform At;
        public Quaternion Rest;
    }

    struct Limb
    {
        public Bone A, B, C, D;        // what it hangs from, it, the next, and what comes after that
        public Vector3 Upper, Lower;   // the ways its two long bones lie at rest
        public bool Arm;
        public Helper[] Of;
    }

    Limb[] limbs;

    void Awake() => Find();

    void LateUpdate() => Apply();

    /// <summary>Finds the bones again. Call it if the character's skeleton is replaced.</summary>
    public void Find()
    {
        // How each bone rests is read from the meshes it holds, so it doesn't matter what pose the character is in now.
        var rest = new System.Collections.Generic.Dictionary<Transform, Matrix4x4>();
        foreach (var skin in GetComponentsInChildren<SkinnedMeshRenderer>(true))
        {
            if (skin.sharedMesh == null) continue;
            var bones = skin.bones;
            var binds = skin.sharedMesh.bindposes;
            for (int i = 0; i < bones.Length && i < binds.Length; i++)
                if (bones[i] != null && !rest.ContainsKey(bones[i])) rest[bones[i]] = binds[i].inverse;
        }
        var named = new System.Collections.Generic.Dictionary<string, Transform>();
        foreach (var bone in rest.Keys)
        {
            string name = bone.name.Substring(bone.name.LastIndexOf(':') + 1);
            if (!named.ContainsKey(name)) named[name] = bone;
        }

        var found = new System.Collections.Generic.List<Limb>();
        foreach (string side in new[] { "Left", "Right" })
        {
            string s = side == "Left" ? "_L" : "_R";
            Add(true, side + "Shoulder", side + "Arm", side + "ForeArm", side + "Hand",
                "Shoulder" + s, "Arm_1" + s, "Arm_2" + s, "Elbow" + s, "Forearm_1" + s, "Forearm_2" + s, "Forearm_3" + s, "Wrist" + s);
            Add(false, "Hips", side + "UpLeg", side + "Leg", side + "Foot", "Hip" + s, "Thigh" + s, "Knee" + s, "Shin" + s, "Ankle" + s);
        }
        limbs = found.ToArray();

        void Add(bool arm, string a, string b, string c, string d, params string[] helpers)
        {
            foreach (string n in new[] { a, b, c, d })
                if (!named.ContainsKey(n)) return;
            var of = new Helper[helpers.Length];
            for (int i = 0; i < helpers.Length; i++)
            {
                if (!named.TryGetValue("Helper_" + helpers[i], out var at))
                {
                    // Characters exported before Wundur had these are helped as they were.
                    if (i < (arm ? 7 : 3)) return;
                    continue;
                }
                of[i] = new Helper { At = at, Rest = rest[at].rotation };
            }
            Vector3 Place(string n) => rest[named[n]].GetColumn(3);
            Vector3 upper = (Place(c) - Place(b)).normalized, lower = (Place(d) - Place(c)).normalized;
            // The file rests in a T-pose, but the helpers go by the relaxed stance the body was made in. The one at
            // each joint lies halfway between the two, which tells how far each limb was turned to get to the T.
            Quaternion toUpper = Quaternion.FromToRotation(Relaxed(of[0].Rest, upper), upper);
            Quaternion toLower = Quaternion.FromToRotation(Relaxed(of[arm ? 3 : 2].Rest, lower), lower) * toUpper;
            // The hand's own turn there shows between the first and the last of the forearm's.
            Quaternion toEnd = toLower;
            if (arm) toEnd = Turned(lower, About(of[6].Rest * Quaternion.Inverse(of[4].Rest), lower)) * toLower;
            Quaternion bend = Quaternion.identity;
            if (arm && of[7].At != null) bend = of[7].Rest * Quaternion.Inverse(of[6].Rest);
            if (!arm && of[3].At != null && of[4].At != null)
            {
                // The knee's and the shin's lie alike in that stance, so between them the foot's turn shows.
                var with = new Limb { Upper = Quaternion.Inverse(toUpper) * upper, Lower = Quaternion.Inverse(toLower) * lower };
                var t = Turns(with, Quaternion.identity, toUpper, toLower, toLower);
                Quaternion plain = t[3] * Quaternion.Inverse(t[2]) * of[2].Rest;
                toEnd = Turned(lower, About(of[3].Rest * Quaternion.Inverse(plain), lower)) * toLower;
                bend = of[4].Rest * Quaternion.Inverse(of[3].Rest);
            }
            // Its joint's helper is bent half as far as it is.
            toEnd = bend * bend * toEnd;
            Bone Of(string n, Quaternion to) => new Bone { At = named[n], Back = Quaternion.Inverse(rest[named[n]].rotation) * to };
            var limb = new Limb
            {
                A = Of(a, Quaternion.identity), B = Of(b, toUpper), C = Of(c, toLower), D = Of(d, toEnd), Arm = arm, Of = of,
                Upper = Quaternion.Inverse(toUpper) * upper, Lower = Quaternion.Inverse(toLower) * lower,
            };
            // How the helpers themselves were turned in that stance.
            var turns = Turns(limb, Quaternion.identity, toUpper, toLower, toEnd);
            for (int i = 0; i < of.Length; i++) if (of[i].At != null) of[i].Rest = Quaternion.Inverse(turns[i]) * of[i].Rest;
            found.Add(limb);
        }
    }

    /// <summary>Puts the helper bones where they belong in the pose the character has now.</summary>
    public void Apply()
    {
        if (limbs == null) Find();
        foreach (var l in limbs)
        {
            // How far each bone is turned from the relaxed stance.
            var turns = Turns(l, l.A.At.rotation * l.A.Back, l.B.At.rotation * l.B.Back, l.C.At.rotation * l.C.Back, l.D.At.rotation * l.D.Back);
            for (int i = 0; i < l.Of.Length; i++) if (l.Of[i].At != null) l.Of[i].At.rotation = turns[i] * l.Of[i].Rest;
        }
    }

    static readonly Quaternion[] turned = new Quaternion[8];

    /// <summary>How far each helper of a limb is turned, with the limb's own bones turned so far.</summary>
    static Quaternion[] Turns(Limb l, Quaternion a, Quaternion b, Quaternion c, Quaternion d)
    {
        // Each joint's bend on what it hangs from, apart from its turn about its own length.
        Quaternion root = Quaternion.Inverse(a) * b, mid = Quaternion.Inverse(b) * c;
        float turn = About(root, l.Upper), over = About(mid, l.Lower);
        root *= Turned(l.Upper, -turn);
        mid *= Turned(l.Lower, -over);

        int i = 0;
        turned[i++] = a * Half(root);
        turned[i++] = a * root;
        if (l.Arm) turned[i++] = a * root * Turned(l.Upper, turn * 0.5f);
        turned[i++] = b * Half(mid);
        // What the hand or the foot turns, and then how it is bent.
        Quaternion on = Quaternion.Inverse(c) * d;
        float end = About(on, l.Lower);
        if (l.Arm)
        {
            // It is shared along the whole forearm.
            turned[i++] = b * mid;
            turned[i++] = b * mid * Turned(l.Lower, (over + end) * 0.5f);
            turned[i++] = b * mid * Turned(l.Lower, over + end);
        }
        else turned[i++] = c * Turned(l.Lower, end);
        turned[i] = c * Turned(l.Lower, end) * Half(Turned(l.Lower, -end) * on);
        return turned;
    }

    /// <summary>The way a limb lay in the relaxed stance: as far to the other side of its joint's helper (whose Y lies along it) as it lies now.</summary>
    static Vector3 Relaxed(Quaternion helper, Vector3 now)
    {
        Vector3 half = helper * Vector3.up;
        return 2f * Vector3.Dot(half, now) * half - now;
    }

    static Quaternion Half(Quaternion q) => Quaternion.Slerp(Quaternion.identity, q, 0.5f);

    static Quaternion Turned(Vector3 way, float radians) => Quaternion.AngleAxis(radians * Mathf.Rad2Deg, way);

    /// <summary>How far a turn is one about this way, in radians, to either side.</summary>
    static float About(Quaternion q, Vector3 way)
    {
        float angle = 2f * Mathf.Atan2(q.x * way.x + q.y * way.y + q.z * way.z, q.w);
        return angle > Mathf.PI ? angle - 2f * Mathf.PI : angle < -Mathf.PI ? angle + 2f * Mathf.PI : angle;
    }
}
