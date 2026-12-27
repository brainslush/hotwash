//! What a scene draws: plain numbers in world metres, no type of the renderer.

/// Lists of a layer that should be equally long and are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("layer {id:?}: its lists differ in length")]
pub struct LayerError {
    /// The layer's id.
    pub id: &'static str,
}

/// One thing to draw. Later layers come in later on top.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Layer {
    /// Round points.
    Points(Points),
    /// Straight lines.
    Lines(Lines),
}

/// Points of one size, each with its colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Points {
    id: &'static str,
    places: Vec<[f32; 3]>,
    colours: Vec<[u8; 4]>,
    radius_m: f32,
}

impl Points {
    /// Points at `places` (east, north, height in metres) with one red, green, blue, alpha each.
    /// The id is the plugin's own and stays the same from frame to frame.
    ///
    /// # Errors
    /// [`LayerError`] when there is not one colour for each place.
    pub fn new(
        id: &'static str,
        places: Vec<[f32; 3]>,
        colours: Vec<[u8; 4]>,
        radius_m: f32,
    ) -> Result<Self, LayerError> {
        if places.len() != colours.len() {
            return Err(LayerError { id });
        }
        Ok(Self {
            id,
            places,
            colours,
            radius_m,
        })
    }

    /// The layer's id.
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Where they are.
    #[must_use]
    pub fn places(&self) -> &[[f32; 3]] {
        &self.places
    }

    /// Their colours.
    #[must_use]
    pub fn colours(&self) -> &[[u8; 4]] {
        &self.colours
    }

    /// Their radius in metres.
    #[must_use]
    pub fn radius_m(&self) -> f32 {
        self.radius_m
    }
}

/// Lines of one colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    id: &'static str,
    from: Vec<[f32; 3]>,
    to: Vec<[f32; 3]>,
    colour: [u8; 4],
}

impl Lines {
    /// Lines between each `from` and its `to` (east, north, height in metres).
    /// The id is the plugin's own and stays the same from frame to frame.
    ///
    /// # Errors
    /// [`LayerError`] when there is not one end for each start.
    pub fn new(
        id: &'static str,
        from: Vec<[f32; 3]>,
        to: Vec<[f32; 3]>,
        colour: [u8; 4],
    ) -> Result<Self, LayerError> {
        if from.len() != to.len() {
            return Err(LayerError { id });
        }
        Ok(Self {
            id,
            from,
            to,
            colour,
        })
    }

    /// The layer's id.
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Where they start.
    #[must_use]
    pub fn from(&self) -> &[[f32; 3]] {
        &self.from
    }

    /// Where they end.
    #[must_use]
    pub fn to(&self) -> &[[f32; 3]] {
        &self.to
    }

    /// Their colour.
    #[must_use]
    pub fn colour(&self) -> [u8; 4] {
        self.colour
    }
}
