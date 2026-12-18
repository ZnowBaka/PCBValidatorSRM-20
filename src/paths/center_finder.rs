pub fn findocenter(circle: Vec<[f64; 2]>) -> [f64; 2]{
    let center: [f64;2];

    let n = circle.len() as f64;

    let mut cx = 0.0;    
    let mut cy = 0.0;

    for point in circle.clone(){
        cx += point[0];
        cy += point[1];
    }
    cx = cx / n;
    cy = cy / n;

    let mut Suu = 0.0;
    let mut Svv = 0.0;
    let mut Suv = 0.0;
    let mut Suuu = 0.0;
    let mut Svvv = 0.0;
    let mut Suvv = 0.0;
    let mut Svuu = 0.0;

    for point in circle.clone(){
        let u = point[0] - cx;
        let v = point[1] - cy;
        Suu += u * u;
        Svv += v * v;
        Suv += u * v;
        Suuu += u * u * u;
        Svvv += v * v * v;
        Suvv += u * (v * v);
        Svuu += v * (u * u);
    }


    let det = Suu * Svv - Suv * Suv;

    let q = det / ((Suu + Svv) * (Suu + Svv));
    if q < 0.001{
        return [0.0,0.0]
    }

    let a = ((Suuu + Suvv) / 2.0 * Svv  -  Suv * (Svvv + Svuu) / 2.0) / det;
    let b = (Suu * (Svvv + Svuu) / 2.0  -  Suv * (Suuu + Suvv) / 2.0) / det;

    center = [
        cx + a,
        cy + b
    ];
    center
}
