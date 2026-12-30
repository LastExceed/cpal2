use std::ops::{Add, AddAssign, Sub, SubAssign};
use std::time::Duration;

use crate::FrameCount;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Correlation {
	/// Number of frames since the start of the stream.
	/// Represents the first frame in a given buffer.
    pub position : FrameCount,
	/// Real-time correlation to [`Self::position`].
    pub timestamp: StreamInstant
}

/// Similar to [`std::time::Instant`],
/// but with a different reference time.
/// The two cannot be correlated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreamInstant(pub(crate) u128);

impl Add<Duration> for StreamInstant {
	type Output = Self;

	fn add(self, rhs: Duration) -> Self::Output {
		Self(self.0 + rhs.as_nanos())
	}
}

impl Sub<Duration> for StreamInstant {
	type Output = Self;

	fn sub(self, rhs: Duration) -> Self::Output {
		Self(self.0 - rhs.as_nanos())
	}
}

impl AddAssign<Duration> for StreamInstant {
	fn add_assign(&mut self, rhs: Duration) {
		self.0 += rhs.as_nanos();
	}
}

impl SubAssign<Duration> for StreamInstant {
	fn sub_assign(&mut self, rhs: Duration) {
		self.0 -= rhs.as_nanos();
	}
}

impl Sub<Self> for StreamInstant {
	type Output = Duration;

	fn sub(self, rhs: Self) -> Self::Output {
		Duration::from_nanos_u128(self.0 - rhs.0)
	}
}

