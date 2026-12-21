# JPEG の復号と配置の回帰

9個のSVGは同じ64×64の `upstream/resvg/tests/resources/image.jpg` を参照する。両方のRGBファイルとも左上から行順に8ビットのRGBが並び、ヘッダーは含まない。元画像のライセンスと来歴は上流素材と同じ。

- `image-resvg.rgb` は元の参照PNGで使用した色を再現する。zune-jpeg 0.5.15、zune-core 0.5.5の既定設定でRGBAへ復号し、全て255と確認したアルファだけを取り除いた。これを可逆圧縮した対照で上流PNGとの比較を維持する。
- `image-libjpeg.rgb` はlibjpeg-turbo 3.2.1の `djpeg -rgb image.jpg` が出力するPPMのRGB本体。Chrome 160.0.8195.44のCanvasで等倍に描き、getImageDataから得たRGBと全4096画素が一致した。入力ファイルと両方のRGBは検査でSHA-256を照合する。

旧版と新版では90画素で成分に最大2の差がある。実際のJPEGを含むSVGは、同じ座標に独立した復号値を与えた対照と描画後の全バイトを比較する。元のPNG、JPEG、SVG、比較のしきい値はそのまま使う。
