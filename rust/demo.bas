
def text ring { content = "◯" fontSize = 36% x = 50% y = 44% anchorX = 0.5 anchorY = 0.5 color = 0x6FB7E8 alpha = 1 rotateZ = 0 fontFamily = "Noto Sans CJK SC" bold = 0 duration = 6s }
def text orbit { content = "✦" fontSize = 2.4% x = 50% y = 0% anchorX = 0.5 anchorY = 0.5 color = 0xFFE066 alpha = 0 parent = "ring" fontFamily = "Noto Sans CJK SC" bold = 1 duration = 6s }
def text title { content = "月色真美" fontSize = 7% x = 50% y = 58% anchorX = 0.5 anchorY = 0.5 color = 0xF4F2FF alpha = 0 fontFamily = "Noto Serif CJK SC" bold = 1 duration = 6s }
def text sub { content = "Rust 原生渲染 · 父级级联" fontSize = 2.05% x = 50% y = 69% anchorX = 0.5 anchorY = 0.5 color = 0x9FD8FF alpha = 0 fontFamily = "Noto Sans CJK SC" bold = 1 duration = 6s }
def text dot { content = "·" fontSize = 1.8% x = 50% y = 44% anchorX = 0.5 anchorY = 0.5 color = 0xFFFFFF alpha = 0 fontFamily = "Noto Sans CJK SC" bold = 0 duration = 6s }

set ring { alpha = 0 } 0.4s
then set ring { alpha = 0.55 } 0.9s
then set ring { rotateZ = 180 } 4.7s

set orbit { alpha = 0 } 0.4s
then set orbit { alpha = 1 } 0.9s
then set orbit { alpha = 1 } 4.7s

set title { alpha = 0 y = 58% } 0.4s
then set title { alpha = 1 } 0.8s
then set title { y = 56% alpha = 1 } 1.2s
then set title { alpha = 0 } 0.6s
then set title { content = "月が綺麗ね" color = 0xFFE066 y = 58% alpha = 1 } 0s
then set title { alpha = 1 } 0.4s
then set title { alpha = 1 } 1.4s
then set title { alpha = 0 } 0.8s

set sub { alpha = 0 y = 69% } 0.8s
then set sub { alpha = 0.9 } 0.7s
then set sub { y = 67% } 1.5s
then set sub { alpha = 0 } 0.6s

set dot { alpha = 0 } 0.5s
then set dot { alpha = 0.8 } 0.5s
then set dot { alpha = 0 } 5s
