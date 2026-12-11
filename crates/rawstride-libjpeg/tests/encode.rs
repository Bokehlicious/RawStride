use rawstride_libjpeg::{Decoder, Encoder, Rgb8, Scale};

#[test]
fn an_encoded_gradient_decodes_at_its_original_size_and_colour() {
    let (width, height) = (64, 48);
    let image = Rgb8 {
        width,
        height,
        data: (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [(x * 4) as u8, (y * 5) as u8, 80]))
            .collect(),
    };
    let jpeg = Encoder::new().unwrap().encode(&image, 80).unwrap();
    let decoded = Decoder::new().unwrap().decode(&jpeg, Scale::Full).unwrap();
    assert_eq!((decoded.width, decoded.height), (width, height));
    assert_eq!(decoded.data.len(), image.data.len());

    for channel in 0..3 {
        let total: u32 = image
            .data
            .iter()
            .zip(&decoded.data)
            .skip(channel)
            .step_by(3)
            .map(|(before, after)| u32::from(before.abs_diff(*after)))
            .sum();
        let mean = f64::from(total) / f64::from(width * height);
        assert!(mean < 8.0, "channel {channel}: mean difference {mean}");
    }
}

#[test]
fn invalid_image_sizes_data_lengths_and_qualities_are_errors() {
    let mut encoder = Encoder::new().unwrap();
    for (width, height, len) in [
        (1, 1, 2),
        (1, 1, 4),
        (0, 1, 0),
        (1, 0, 0),
        (u32::MAX, 1, 0),
        (1, u32::MAX, 0),
        (i32::MAX as u32, 1, 0),
    ] {
        let image = Rgb8 {
            width,
            height,
            data: vec![0; len],
        };
        assert!(
            encoder.encode(&image, 80).is_err(),
            "{image:?}, {len} bytes"
        );
    }

    let image = Rgb8 {
        width: 1,
        height: 1,
        data: vec![0; 3],
    };
    for quality in [0, 101] {
        assert!(
            encoder.encode(&image, quality).is_err(),
            "quality {quality}"
        );
    }
}
