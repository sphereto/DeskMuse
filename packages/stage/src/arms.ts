// Places she puts her hands, as angles (radians) on the model's normalized bones, worked out on Koharu. A right arm is
// written as if it were a left one; `VrmCharacter` mirrors it. Used for standing around and for body language.

export type Turn = readonly [number, number, number];

export interface Arm {
  upper: Turn;
  lower: Turn;
  hand?: Turn;
}
export interface ArmPose {
  left?: Arm;
  right?: Arm;
}

export const ARMS = {
  /** Hands one over the other in front of her. */
  front: {
    left: { upper: [-0.242, -0.593, -1.314], lower: [0.302, -0.907, 0], hand: [0, -0.067, -0.67] },
    right: { upper: [-0.088, -0.611, -1.218], lower: [0.298, -1.118, 0], hand: [0, -0.003, -0.688] },
  },
  /** On her thighs, palms down, while she kneels. */
  thighs: {
    left: { upper: [0.26, -0.999, -0.884], lower: [0.278, -0.853, 0], hand: [0, 0.17, 0.631] },
    right: { upper: [0.213, -0.999, -0.898], lower: [0.365, -0.819, 0], hand: [0, 0.162, 0.672] },
  },
  /** Hands together behind her back. */
  back: {
    left: { upper: [0.829, -0.801, -0.941], lower: [0.823, -1.128, 0], hand: [0, 0.012, 0.378] },
    right: { upper: [0.922, -0.782, -0.825], lower: [0.701, -1.323, 0], hand: [0, 0.152, 0.306] },
  },
  /** Hands on her hips. */
  hips: {
    left: { upper: [0.671, -0.107, -0.716], lower: [0.407, -1.611, 0], hand: [0, -0.4, 0.575] },
    right: { upper: [0.585, 0.003, -0.751], lower: [0.501, -1.618, 0], hand: [0, -0.4, 0.493] },
  },
  /** Hands together in front of her chest. */
  chest: {
    left: { upper: [-0.154, -0.708, -1.11], lower: [0.154, -1.744, 0], hand: [0, -0.4, 0.674] },
    right: { upper: [0.023, -0.933, -0.941], lower: [-0.061, -1.733, 0], hand: [0, -0.4, 0.753] },
  },
  /** Both palms up in front of her: whoa. */
  palms: {
    left: { upper: [-0.063, -0.087, -1.133], lower: [0.077, -2.153, 0], hand: [0, 0.167, 0.8] },
    right: { upper: [-0.024, -0.171, -1.13], lower: [-0.017, -2.157, 0], hand: [0, 0.186, 0.799] },
  },
  /** Hand over her mouth. */
  mouth: {
    right: { upper: [-0.161, -1.025, -0.589], lower: [-0.483, -2.19, 0], hand: [0, -0.4, 0.646] },
  },
  /** One hand out, palm up, as people do when they explain something. */
  tell: {
    right: { upper: [-0.075, 0.017, -1.431], lower: [-0.025, -1.511, 0], hand: [0, -0.399, 0.755] },
  },
} satisfies Record<string, ArmPose>;
export type ArmPoseName = keyof typeof ARMS;
