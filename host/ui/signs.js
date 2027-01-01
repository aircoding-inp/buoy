// The signs of marks and of stops: drawn once here, for the page and, over the game, for the painter (signs.rs reads this file as text). So
// each stands on one line, its strokes have only corners, `M` and `L`, in a square of 24, and curves are many of those.
// `says`: ready sentences. A mark that is put down without a word says the first. `name`: what it is called where it is chosen.
export const SIGNS = {
  eye: { d: 'M2 12L3.2 11L4.5 9.7L5.8 8.5L7 7.4L8.2 6.5L9.5 5.8L10.8 5.4L12 5.2L13.2 5.4L14.5 5.8L15.8 6.5L17 7.4L18.2 8.5L19.5 9.7L20.8 11L22 12L20.8 13L19.5 14.3L18.2 15.5L17 16.6L15.8 17.5L14.5 18.2L13.2 18.6L12 18.8L10.8 18.6L9.5 18.2L8.2 17.5L7 16.6L5.8 15.5L4.5 14.3L3.2 13L2 12M15 12L14.8 13.1L14.1 14.1L13.1 14.8L12 15L10.9 14.8L9.9 14.1L9.2 13.1L9 12L9.2 10.9L9.9 9.9L10.9 9.2L12 9L13.1 9.2L14.1 9.9L14.8 10.9L15 12', says: ['留意这里', '看看上面', '看看下面', '看看后面', '里面有箱子', '里面有机关', '这里有密道', '抬头看'], name: '留意' },
  up: { d: 'M3 20L9 20L9 15L14 15L14 10L19 10L19 4', says: ['从这里上去', '从这里爬上去', '从这里跳上去', '上去能到屋顶', '沿着楼梯往上', '沿着墙往上', '沿着管道往上'], name: '往上' },
  down: { d: 'M12 4L12 18M6 12L12 18L18 12', says: ['从这里跳下去', '从这里往下走', '下面有箱子', '下面有入口', '下面有平台', '跳下去回不来'], name: '往下' },
  hook: { d: 'M12 3L12 13L10.7 13.2L9.5 13.9L8.6 14.9L8.1 16.1L8 17.4L8.4 18.7L9.2 19.8L10.3 20.6L11.6 21L12.9 20.9L14.1 20.4L15.1 19.5L15.8 18.3L16 17M9 6L15 6', says: ['用钩爪上去', '用钩爪荡过去', '钩爪点在上面', '钩爪点在对面', '钩爪点在屋檐下'], name: '钩爪' },
  door: { d: 'M6 21L6 4L18 4L18 21M3 21L21 21M14.5 12.5L14.6 12.5', says: ['从这里进去', '门要钥匙', '门要从里面开', '门晚上才开', '门没锁'], name: '入口' },
  swords: { d: 'M4 4L17 17M20 4L7 17M14 20L20 14M10 20L4 14', says: ['前面有敌人', '前面有精英', '前面有首领', '前面有埋伏', '先回满血', '先换队伍'], name: '敌人' },
  warn: { d: 'M12 3L22 21L2 21L12 3M12 10L12 15M12 18L12.1 18', says: ['小心脚下', '小心陷阱', '小心掉下去', '先开机关', '先拿箱子', '下去回不来', '下去要绕很远'], name: '小心' },
  star: { d: 'M12 3.2L14.5 9.3L21.1 9.8L16.1 14.1L17.6 20.6L12 17.1L6.4 20.6L7.9 14.1L2.9 9.8L9.5 9.3L12 3.2', says: ['站在这里很好看', '拍照很好看', '日落时来很好看', '晚上来很好看', '雨天来很好看'], name: '风景' },
};
export const JUMP = 'M3 14L4.2 10.6L6 8.1L8.4 6.8L10.8 7.2L12.7 9L13.7 11.6L14 15L14 20M9.5 15.5L14 20L18.5 15.5';
export const TELEPORT = 'M12 3L19 12L12 21L5 12L12 3M12 9L12 15';
